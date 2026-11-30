import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { AwilixContainer } from "awilix";
import type { DataSource } from "typeorm";
import type { Cradle } from "../../src/container.ts";
import type { JobRecord } from "../../src/entities/job.ts";
import { REPO_ROOT, SERVICE_ROOT, waitFor } from "../support.ts";
import {
	appliedMigrations,
	emptyTables,
	migratedContainer,
	tableExists,
} from "./support.ts";

const ENTRY_POINT: string = join(
	SERVICE_ROOT,
	"apps",
	"location-service",
	"src",
	"main.ts",
);
// The probe reads the variable on purpose: it proves Bun does not load .env files.
const DOTENV_PROBE: string =
	"console.log(process.env.LOCATION_SERVICE_DOTENV_PROBE ?? 'unset')";

type Child = Bun.Subprocess<"ignore", "pipe", "pipe">;

/** Startup loads the app, connects and migrates; the tests that wait for it outlast its deadline. */
const STARTUP_TIMEOUT_MS: number = 15000;

function spawn(args: string[], cwd: string): Child {
	return Bun.spawn([process.execPath, ...args], {
		cwd,
		stdout: "pipe",
		stderr: "pipe",
	});
}

async function directoryWithDotenv(): Promise<string> {
	const directory: string = await mkdtemp(join(tmpdir(), "location-service-"));
	await writeFile(
		join(directory, ".env"),
		"LOCATION_SERVICE_DOTENV_PROBE=from-dotenv\n",
	);
	return directory;
}

async function stdoutOf(args: string[], cwd: string): Promise<string> {
	const child: Child = spawn(args, cwd);
	return (await new Response(child.stdout).text()).trim();
}

interface ConfigFile {
	path: string;
	/** The free port the service is to listen on. */
	port: number;
}

interface ConfigChanges {
	databasePort?: number;
	logLevel?: string;
}

/** The test configuration on a free port, with the changes applied. */
async function configFile(changes: ConfigChanges = {}): Promise<ConfigFile> {
	const probe: Bun.Server<undefined> = Bun.serve({
		port: 0,
		fetch: (): Response => new Response(""),
	});
	const port: number = probe.port ?? 0;
	await probe.stop(true);

	let text: string = (
		await readFile(
			join(REPO_ROOT, "config", "location-service.test.toml"),
			"utf8",
		)
	).replace("port = 43260", `port = ${String(port)}`);
	if (changes.databasePort !== undefined) {
		text = text.replace(
			"port = 43262",
			`port = ${String(changes.databasePort)}`,
		);
	}
	if (changes.logLevel !== undefined) {
		text = text.replace(`level = "silent"`, `level = "${changes.logLevel}"`);
	}
	const path: string = join(
		await mkdtemp(join(tmpdir(), "location-service-")),
		"service.toml",
	);
	await writeFile(path, text);
	return { path, port };
}

/** Starts the entry point, waits for its /health and stops it again; answers the health body. */
async function healthOfEntryPoint(): Promise<unknown> {
	const { path, port }: ConfigFile = await configFile();
	const child: Child = spawn([ENTRY_POINT, "--config", path], SERVICE_ROOT);
	try {
		let body: unknown;
		await waitFor(async (): Promise<boolean> => {
			try {
				body = await (
					await fetch(`http://127.0.0.1:${String(port)}/health`)
				).json();
				return true;
			} catch {
				return false;
			}
		}, 10000);
		return body;
	} finally {
		child.kill();
		await child.exited;
	}
}

test(
	"the entry point listens on the configured port and reports its version",
	async () => {
		expect(await healthOfEntryPoint()).toEqual({
			status: "ok",
			version: "dev",
		});
	},
	STARTUP_TIMEOUT_MS,
);

describe("migrations at startup", () => {
	let container: AwilixContainer<Cradle>;
	let dataSource: DataSource;

	beforeAll(async (): Promise<void> => {
		container = await migratedContainer();
		dataSource = container.cradle.dataSource;
	});

	afterAll(async (): Promise<void> => {
		await container.dispose();
	});

	test(
		"an emptied database gets its tables before the service listens",
		async () => {
			await dataSource.dropDatabase();
			expect(await tableExists(dataSource, "places")).toBe(false);
			expect(await healthOfEntryPoint()).toMatchObject({ status: "ok" });
			expect(await tableExists(dataSource, "places")).toBe(true);
			expect(await appliedMigrations(dataSource)).toEqual([
				"CreatePlaces1795996800000",
				"CreateJobs1796000400000",
			]);
		},
		STARTUP_TIMEOUT_MS,
	);

	test(
		"a migrated database gets no migration, and the service listens",
		async () => {
			await dataSource.runMigrations();
			const before: unknown = await dataSource.query(
				`SELECT * FROM "migrations" ORDER BY "id"`,
			);
			expect(await healthOfEntryPoint()).toMatchObject({ status: "ok" });
			expect(
				await dataSource.query(`SELECT * FROM "migrations" ORDER BY "id"`),
			).toEqual(before);
		},
		STARTUP_TIMEOUT_MS,
	);

	test(
		"an unreachable database stops the service with status 1 before it listens",
		async () => {
			// 43269 is reserved for the project and nothing listens on it.
			const { path }: ConfigFile = await configFile({
				databasePort: 43269,
				logLevel: "info",
			});
			const child: Child = spawn([ENTRY_POINT, "--config", path], SERVICE_ROOT);
			const [stdout, exitCode]: [string, number] = await Promise.all([
				new Response(child.stdout).text(),
				child.exited,
			]);
			expect(exitCode).toBe(1);
			const messages: unknown[] = stdout
				.trim()
				.split("\n")
				.map(
					(line: string): unknown => (JSON.parse(line) as { msg: unknown }).msg,
				);
			expect(messages).toContain("Database migration failed");
			expect(messages).not.toContain("Listening");
		},
		STARTUP_TIMEOUT_MS,
	);
});

describe("jobs at startup", () => {
	test(
		"with its port taken, the service exits non-zero having failed the job left running, and leaves the queued job queued",
		async () => {
			const container: AwilixContainer<Cradle> = await migratedContainer();
			const { path, port }: ConfigFile = await configFile();
			const taken: Bun.Server<undefined> = Bun.serve({
				hostname: "127.0.0.1",
				port,
				fetch: (): Response => new Response(""),
			});
			try {
				const now: Date = new Date();
				const record: Omit<JobRecord, "id" | "status"> = {
					from: "llh",
					to: "ecef",
					origin: null,
					total: 1,
					processed: 0,
					error: null,
					createdAt: now,
					updatedAt: now,
					startedAt: null,
					finishedAt: null,
				};
				const running: JobRecord = {
					...record,
					id: Bun.randomUUIDv7(),
					status: "running",
					startedAt: now,
				};
				const queued: JobRecord = {
					...record,
					id: Bun.randomUUIDv7(),
					status: "queued",
				};
				for (const job of [running, queued]) {
					await container.cradle.jobRepository.insert(job, [
						{ latitude: 1, longitude: 2, height: 0 },
					]);
				}

				const child: Child = spawn(
					[ENTRY_POINT, "--config", path],
					SERVICE_ROOT,
				);
				const [, exitCode]: [string, number] = await Promise.all([
					new Response(child.stderr).text(),
					child.exited,
				]);
				expect(exitCode).not.toBe(0);
				expect(
					await container.cradle.jobRepository.findById(running.id),
				).toMatchObject({ status: "failed", error: "interrupted" });
				expect(
					await container.cradle.jobRepository.findById(queued.id),
				).toEqual(queued);
			} finally {
				await taken.stop(true);
				await emptyTables(container.cradle.dataSource);
				await container.dispose();
			}
		},
		STARTUP_TIMEOUT_MS,
	);
});

describe("entry point", () => {
	test("exits non-zero with a usage message without --config", async () => {
		const child: Child = spawn([ENTRY_POINT], SERVICE_ROOT);
		const [stderr, exitCode]: [string, number] = await Promise.all([
			new Response(child.stderr).text(),
			child.exited,
		]);
		expect(exitCode).not.toBe(0);
		expect(stderr).toContain("Usage:");
	});

	test("exits non-zero naming the invalid keys before listening", async () => {
		const file: string = join(
			await mkdtemp(join(tmpdir(), "location-service-")),
			"bad.toml",
		);
		await writeFile(file, '[http]\nhost = "127.0.0.1"\nport = 0\nbogus = 1\n');
		const child: Child = spawn([ENTRY_POINT, "--config", file], SERVICE_ROOT);
		const [stderr, exitCode]: [string, number] = await Promise.all([
			new Response(child.stderr).text(),
			child.exited,
		]);
		expect(exitCode).not.toBe(0);
		expect(stderr).toContain("http.bogus");
		expect(stderr).toContain("http.shutdown_grace_ms");
		expect(stderr).toContain("database");
	});
});

describe(".env files", () => {
	test("Bun loads them by default, which is why the workspace turns it off", async () => {
		expect(
			await stdoutOf(["-e", DOTENV_PROBE], await directoryWithDotenv()),
		).toBe("from-dotenv");
	});

	test("the workspace bunfig.toml stops Bun from loading them", async () => {
		const bunfig: string = join(SERVICE_ROOT, "bunfig.toml");
		expect(
			await stdoutOf(
				[`--config=${bunfig}`, "-e", DOTENV_PROBE],
				await directoryWithDotenv(),
			),
		).toBe("unset");
	});
});
