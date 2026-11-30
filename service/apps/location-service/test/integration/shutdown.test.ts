import { expect, test } from "bun:test";
import type { Job } from "@location-mcp/contracts";
import type { AwilixContainer } from "awilix";
import type { Context } from "hono";
import type { DataSource } from "typeorm";
import type { App } from "../../src/app.ts";
import { createApp } from "../../src/app.ts";
import type { ServiceConfig } from "../../src/config.ts";
import type { Cradle } from "../../src/container.ts";
import { migrateDatabase } from "../../src/database.ts";
import type { IRunningService } from "../../src/service.ts";
import { startService } from "../../src/service.ts";
import type { TestContainer } from "../support.ts";
import {
	createTestContainer,
	loadTestConfig,
	recordingEventBus,
	rejectionOf,
	waitFor,
} from "../support.ts";
import { migratedContainer, recoverJobs } from "./support.ts";

interface SlowService {
	service: IRunningService;
	dataSource: DataSource;
	base: string;
	/** True once the `/slow` handler has started. */
	isHandling: () => boolean;
	/** Lets the `/slow` handler finish. */
	release: () => void;
}

/** A started service whose `/slow` route answers only after `release()`, with its database connection open. */
async function startSlowService(graceMs?: number): Promise<SlowService> {
	const config: ServiceConfig = await loadTestConfig();
	const { container }: TestContainer = createTestContainer({
		config: {
			...config,
			http: {
				...config.http,
				port: 0,
				shutdown_grace_ms: graceMs ?? config.http.shutdown_grace_ms,
			},
		},
	});
	const dataSource: DataSource = container.cradle.dataSource;
	// Connects as startup does, so there is something to close.
	await migrateDatabase(dataSource);
	const app: App = createApp(container.cradle);

	let handling: boolean = false;
	let release: () => void = (): void => undefined;
	const gate: Promise<void> = new Promise<void>((resolve: () => void): void => {
		release = resolve;
	});
	app.get("/slow", async (c: Context): Promise<Response> => {
		handling = true;
		await gate;
		return c.text("finished");
	});

	const service: IRunningService = startService(container, app);
	const base: string = `http://127.0.0.1:${String(service.port)}`;
	expect(dataSource.isInitialized).toBe(true);

	return {
		service,
		dataSource,
		base,
		isHandling: (): boolean => handling,
		release,
	};
}

test("shutdown lets an in-flight request finish and closes the database connection", async () => {
	const { service, dataSource, base, isHandling, release }: SlowService =
		await startSlowService();

	const inFlight: Promise<Response> = fetch(`${base}/slow`);
	await waitFor(isHandling);

	let stopped: boolean = false;
	const shutdown: Promise<void> = service.shutdown().then((): void => {
		stopped = true;
	});

	// The listener is closed while the request is still being handled.
	await waitFor(
		async (): Promise<boolean> =>
			fetch(`${base}/health`).then(
				(): boolean => false,
				(): boolean => true,
			),
	);
	expect(stopped).toBe(false);

	release();
	const response: Response = await inFlight;
	expect(response.status).toBe(200);
	expect(await response.text()).toBe("finished");

	await shutdown;
	expect(dataSource.isInitialized).toBe(false);
});

test("a request that outlives the grace period does not hold shutdown past it", async () => {
	const graceMs: number = 300;
	const toleranceMs: number = 3000;
	const { service, dataSource, base, isHandling, release }: SlowService =
		await startSlowService(graceMs);

	// The handler never finishes on its own, so only the grace period can end the shutdown.
	const inFlight: Promise<Response | undefined> = fetch(`${base}/slow`).catch(
		(): undefined => undefined,
	);
	await waitFor(isHandling);

	let timer: Timer | undefined;
	const deadline: Promise<"deadline"> = new Promise<"deadline">(
		(resolve: (value: "deadline") => void): void => {
			timer = setTimeout((): void => {
				resolve("deadline");
			}, graceMs + toleranceMs);
		},
	);
	const started: number = performance.now();
	try {
		const outcome: "stopped" | "deadline" = await Promise.race([
			service.shutdown().then((): "stopped" => "stopped"),
			deadline,
		]);
		expect(outcome).toBe("stopped");
	} finally {
		clearTimeout(timer);
		release();
	}
	expect(performance.now() - started).toBeGreaterThanOrEqual(graceMs - 50);
	expect(dataSource.isInitialized).toBe(false);
	await inFlight;
});

test("a step of shutdown that fails leaves the later ones to run, so the database still closes, and shutdown rejects with the failure", async () => {
	const config: ServiceConfig = await loadTestConfig();
	const failure: Error = new Error("bus broken");
	const { container }: TestContainer = createTestContainer({
		config: { ...config, http: { ...config.http, port: 0 } },
		// The first step fails.
		eventBus: {
			...recordingEventBus().eventBus,
			close: (): void => {
				throw failure;
			},
		},
	});
	const dataSource: DataSource = container.cradle.dataSource;
	await migrateDatabase(dataSource);
	const service: IRunningService = startService(container);
	const base: string = `http://127.0.0.1:${String(service.port)}`;

	const error: unknown = await rejectionOf(service.shutdown());
	expect(error).toBeInstanceOf(AggregateError);
	expect((error as AggregateError).errors).toEqual([failure]);
	expect(dataSource.isInitialized).toBe(false);
	expect(
		await fetch(`${base}/health`).then(
			(): boolean => false,
			(): boolean => true,
		),
	).toBe(true);
});

test("shutdown ends an open event stream and does not wait for the grace period", async () => {
	const config: ServiceConfig = await loadTestConfig();
	const graceMs: number = config.http.shutdown_grace_ms;
	const { container }: TestContainer = createTestContainer({
		config: { ...config, http: { ...config.http, port: 0 } },
	});
	const service: IRunningService = startService(container);
	const response: Response = await fetch(
		`http://127.0.0.1:${String(service.port)}/api/v1/events`,
	);
	expect(response.status).toBe(200);
	// Resolves once the stream has ended.
	const body: Promise<string> = response.text();

	let timer: Timer | undefined;
	const deadline: Promise<"deadline"> = new Promise<"deadline">(
		(resolve: (value: "deadline") => void): void => {
			timer = setTimeout((): void => {
				resolve("deadline");
			}, graceMs);
		},
	);
	try {
		const outcome: "stopped" | "deadline" = await Promise.race([
			service.shutdown().then((): "stopped" => "stopped"),
			deadline,
		]);
		expect(outcome).toBe("stopped");
	} finally {
		clearTimeout(timer);
	}
	expect(await body).toBe(": heartbeat\n\n");
});

test("shutdown during a job ends it within the grace period, and the next startup fails it as interrupted", async () => {
	const config: ServiceConfig = await loadTestConfig();
	const graceMs: number = config.http.shutdown_grace_ms;
	const { container }: TestContainer = createTestContainer({
		config: {
			...config,
			http: { ...config.http, port: 0 },
			// Only the abort can end a delay this long.
			jobs: { ...config.jobs, point_delay_ms: 60_000 },
		},
	});
	const dataSource: DataSource = container.cradle.dataSource;
	await migrateDatabase(dataSource);
	await recoverJobs(container);
	const service: IRunningService = startService(container);
	const base: string = `http://127.0.0.1:${String(service.port)}`;

	const submitted: Response = await fetch(`${base}/api/v1/conversions/batch`, {
		method: "POST",
		headers: { "Content-Type": "application/json" },
		body: JSON.stringify({
			from: "llh",
			to: "ecef",
			points: [{ latitude: 1, longitude: 2 }],
		}),
	});
	expect(submitted.status).toBe(202);
	const { id }: Job = (await submitted.json()) as Job;
	await waitFor(
		async (): Promise<boolean> =>
			((await (await fetch(`${base}/api/v1/jobs/${id}`)).json()) as Job)
				.status === "running",
	);

	let timer: Timer | undefined;
	const deadline: Promise<"deadline"> = new Promise<"deadline">(
		(resolve: (value: "deadline") => void): void => {
			timer = setTimeout((): void => {
				resolve("deadline");
			}, graceMs);
		},
	);
	try {
		const outcome: "stopped" | "deadline" = await Promise.race([
			service.shutdown().then((): "stopped" => "stopped"),
			deadline,
		]);
		expect(outcome).toBe("stopped");
	} finally {
		clearTimeout(timer);
	}
	expect(dataSource.isInitialized).toBe(false);

	const restarted: AwilixContainer<Cradle> = await migratedContainer();
	try {
		await recoverJobs(restarted);
		expect(await restarted.cradle.jobRepository.findById(id)).toMatchObject({
			status: "failed",
			error: "interrupted",
		});
	} finally {
		await restarted.cradle.jobRunner.stop();
		await restarted.dispose();
	}
}, 15_000);
