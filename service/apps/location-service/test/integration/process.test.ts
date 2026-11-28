import { describe, expect, test } from "bun:test";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { REPO_ROOT, SERVICE_ROOT, waitFor } from "../support.ts";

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

test("the entry point listens on the configured port and reports its version", async () => {
	const probe: Bun.Server<undefined> = Bun.serve({
		port: 0,
		fetch: (): Response => new Response(""),
	});
	const port: number = probe.port ?? 0;
	await probe.stop(true);

	const template: string = await readFile(
		join(REPO_ROOT, "config", "location-service.test.toml"),
		"utf8",
	);
	const file: string = join(
		await mkdtemp(join(tmpdir(), "location-service-")),
		"service.toml",
	);
	await writeFile(
		file,
		template.replace("port = 43260", `port = ${String(port)}`),
	);

	const child: Child = spawn([ENTRY_POINT, "--config", file], SERVICE_ROOT);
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
		expect(body).toEqual({ status: "ok", version: "dev" });
	} finally {
		child.kill();
		await child.exited;
	}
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
