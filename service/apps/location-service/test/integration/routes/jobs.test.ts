import {
	afterAll,
	afterEach,
	beforeAll,
	beforeEach,
	describe,
	expect,
	test,
} from "bun:test";
import type {
	ConversionRequest,
	ConversionResult,
	ConvertedPoint,
	Job,
	JobResult,
	LlhPoint,
	ProblemDetails,
} from "@location-mcp/contracts";
import type { AwilixContainer } from "awilix";
import type { App } from "../../../src/app.ts";
import { createApp } from "../../../src/app.ts";
import type { JobsConfig } from "../../../src/config.ts";
import type { Cradle } from "../../../src/container.ts";
import type { JobRecord } from "../../../src/entities/job.ts";
import type { IConversionService } from "../../../src/services/conversion-service.ts";
import { waitFor } from "../../support.ts";
import { emptyTables, migratedContainer } from "../support.ts";

const BATCH_PATH: string = "/api/v1/conversions/batch";
const JOBS: string = "/api/v1/jobs";
const ORIGIN: LlhPoint = { latitude: 48.8584, longitude: 2.2945, height: 35 };
/** Far longer than any test may take: only a cancellation or a stop ends it. */
const LONG_DELAY_MS: number = 60_000;
/** For tests that follow a job for a while. */
const FOLLOW_TIMEOUT_MS: number = 15_000;

/** A started service without a listener: migrated, recovered, with its app. */
interface Stack {
	container: AwilixContainer<Cradle>;
	app: App;
}

let database: AwilixContainer<Cradle>;
const stacks: Stack[] = [];

beforeAll(async (): Promise<void> => {
	database = await migratedContainer();
});

beforeEach(async (): Promise<void> => {
	await emptyTables(database.cradle.dataSource);
});

afterEach(async (): Promise<void> => {
	for (const stack of stacks.splice(0)) {
		await stop(stack);
	}
});

afterAll(async (): Promise<void> => {
	await database.dispose();
});

/** Starts as main.ts does: migrations, then recovery, then the routes. */
async function start(
	jobs: Partial<JobsConfig> = {},
	conversionService?: IConversionService,
): Promise<Stack> {
	const container: AwilixContainer<Cradle> = await migratedContainer(
		jobs,
		conversionService === undefined ? {} : { conversionService },
	);
	await container.cradle.jobRunner.recover();
	const stack: Stack = { container, app: createApp(container.cradle) };
	stacks.push(stack);
	return stack;
}

/** Stops as RunningService does: the runner, then the container. */
async function stop(stack: Stack): Promise<void> {
	stacks.splice(stacks.indexOf(stack) >>> 0, 1);
	await stack.container.cradle.jobRunner.stop();
	await stack.container.dispose();
}

function llhPoints(count: number): LlhPoint[] {
	return Array.from(
		{ length: count },
		(_: unknown, index: number): LlhPoint => ({
			latitude: (index % 179) - 89,
			longitude: ((index * 7) % 359) - 179,
			height: index * 10,
		}),
	);
}

async function send(
	app: App,
	method: string,
	path: string,
	body?: unknown,
): Promise<Response> {
	return await app.request(
		path,
		body === undefined
			? { method }
			: {
					method,
					headers: { "Content-Type": "application/json" },
					body: JSON.stringify(body),
				},
	);
}

/** Submits a batch from LLH, checks the 202 and answers the job. */
async function submit(
	app: App,
	points: LlhPoint[],
	target: Partial<ConversionRequest> = { to: "ecef" },
): Promise<Job> {
	const response: Response = await send(app, "POST", BATCH_PATH, {
		from: "llh",
		points,
		...target,
	});
	expect(response.status).toBe(202);
	const job: Job = (await response.json()) as Job;
	expect(response.headers.get("location")).toBe(`${JOBS}/${job.id}`);
	return job;
}

async function read(app: App, id: string): Promise<Job> {
	const response: Response = await send(app, "GET", `${JOBS}/${id}`);
	expect(response.status).toBe(200);
	return (await response.json()) as Job;
}

async function cancel(app: App, id: string): Promise<Response> {
	return await send(app, "DELETE", `${JOBS}/${id}`);
}

/** Polls the job until the condition holds, failing at the deadline; answers every state seen. */
async function follow(
	app: App,
	id: string,
	until: (job: Job) => boolean,
	timeoutMs: number = FOLLOW_TIMEOUT_MS,
): Promise<Job[]> {
	const seen: Job[] = [];
	await waitFor(async (): Promise<boolean> => {
		const job: Job = await read(app, id);
		seen.push(job);
		return until(job);
	}, timeoutMs);
	return seen;
}

function isFinished(job: Job): boolean {
	return ["completed", "failed", "cancelled"].includes(job.status);
}

function hasStatus(status: Job["status"]): (job: Job) => boolean {
	return (job: Job): boolean => job.status === status;
}

function millisBetween(
	from: string | undefined,
	to: string | undefined,
): number {
	return new Date(to ?? "").getTime() - new Date(from ?? "").getTime();
}

describe("submitting and following", () => {
	test("a batch is accepted as queued, at its Location", async () => {
		const { app }: Stack = await start({ point_delay_ms: LONG_DELAY_MS });
		const job: Job = await submit(app, llhPoints(100));
		expect(job).toMatchObject({
			status: "queued",
			from: "llh",
			to: "ecef",
			total: 100,
			processed: 0,
		});
		expect(job).not.toHaveProperty("startedAt");
		expect((await read(app, job.id)).id).toBe(job.id);
	});

	test(
		"a polled job runs with progress that never decreases, and completes",
		async () => {
			const { app }: Stack = await start({
				point_delay_ms: 10,
				progress_interval_ms: 30,
			});
			const job: Job = await submit(app, llhPoints(30));
			const seen: Job[] = await follow(app, job.id, isFinished);
			for (const [index, state] of seen.entries()) {
				expect(["queued", "running", "completed"]).toContain(state.status);
				expect(state.processed).toBeGreaterThanOrEqual(
					seen[index - 1]?.processed ?? 0,
				);
			}
			const last: Job | undefined = seen.at(-1);
			expect(last).toMatchObject({ status: "completed", processed: 30 });
			expect(last?.startedAt).toBeDefined();
			expect(last?.finishedAt).toBeDefined();
		},
		FOLLOW_TIMEOUT_MS,
	);

	test(
		"progress is visible while a job runs",
		async () => {
			const { app }: Stack = await start({
				point_delay_ms: 20,
				progress_interval_ms: 100,
			});
			const job: Job = await submit(app, llhPoints(50));
			const seen: Job[] = await follow(app, job.id, isFinished);
			expect(
				seen.some(
					(state: Job): boolean =>
						state.status === "running" &&
						state.processed > 0 &&
						state.processed < 50,
				),
			).toBe(true);
			expect(seen.at(-1)?.status).toBe("completed");
		},
		FOLLOW_TIMEOUT_MS,
	);

	test(
		"with a delay of 50 ms, 10 points take at least 500 ms from start to finish",
		async () => {
			const { app }: Stack = await start({ point_delay_ms: 50 });
			const job: Job = await submit(app, llhPoints(10));
			const last: Job | undefined = (await follow(app, job.id, isFinished)).at(
				-1,
			);
			expect(last?.status).toBe("completed");
			// Two reads of the clock, around delays whose timers may each fire about 1 ms early:
			// the margin keeps the check clear of that noise and still far above no delay at all.
			expect(
				millisBetween(last?.startedAt, last?.finishedAt),
			).toBeGreaterThanOrEqual(450);
		},
		FOLLOW_TIMEOUT_MS,
	);

	test("a single conversion is not delayed", async () => {
		const { app }: Stack = await start({ point_delay_ms: 10_000 });
		const job: Job = await submit(app, llhPoints(2));
		await follow(app, job.id, hasStatus("running"));
		const started: number = performance.now();
		const response: Response = await send(app, "POST", "/api/v1/conversions", {
			from: "llh",
			to: "ecef",
			point: ORIGIN,
		});
		expect(response.status).toBe(200);
		expect(performance.now() - started).toBeLessThan(1000);
	});
});

describe("results", () => {
	test("each result point equals the single conversion of its input point", async () => {
		const { app }: Stack = await start();
		const points: LlhPoint[] = llhPoints(20);
		const job: Job = await submit(app, points, { to: "enu", origin: ORIGIN });
		await follow(app, job.id, hasStatus("completed"));
		const response: Response = await send(
			app,
			"GET",
			`${JOBS}/${job.id}/result`,
		);
		expect(response.status).toBe(200);
		const { points: converted }: JobResult =
			(await response.json()) as JobResult;
		expect(converted).toHaveLength(points.length);
		for (const [index, point] of points.entries()) {
			const single: Response = await send(app, "POST", "/api/v1/conversions", {
				from: "llh",
				to: "enu",
				origin: ORIGIN,
				point,
			});
			const expected: ConvertedPoint = (
				(await single.json()) as ConversionResult
			).point;
			expect(converted[index]).toEqual(expected);
		}
	});

	test("the result of a running job is 409 job-not-completed with jobStatus running", async () => {
		const { app }: Stack = await start({ point_delay_ms: LONG_DELAY_MS });
		const job: Job = await submit(app, llhPoints(2));
		await follow(app, job.id, hasStatus("running"));
		const response: Response = await send(
			app,
			"GET",
			`${JOBS}/${job.id}/result`,
		);
		expect(response.status).toBe(409);
		expect(await response.json()).toMatchObject({
			type: "/api/v1/problems/job-not-completed",
			status: 409,
			jobStatus: "running",
		});
	});

	test("an unknown job is 404 and a malformed id names the parameter", async () => {
		const { app }: Stack = await start();
		const unknown: Response = await send(
			app,
			"GET",
			`${JOBS}/${Bun.randomUUIDv7()}`,
		);
		expect(unknown.status).toBe(404);
		const malformed: Response = await send(app, "DELETE", `${JOBS}/nope`);
		expect(malformed.status).toBe(400);
		expect(await malformed.json()).toMatchObject({
			errors: [{ parameter: "id" }],
		});
	});
});

describe("cancelling", () => {
	test(
		"a running job is cancelled at once, and its progress changes no more",
		async () => {
			const { app }: Stack = await start({
				concurrency: 1,
				point_delay_ms: 20,
				progress_interval_ms: 50,
			});
			const job: Job = await submit(app, llhPoints(100));
			const next: Job = await submit(app, llhPoints(1));
			await follow(app, job.id, (state: Job): boolean => state.processed > 0);
			const response: Response = await cancel(app, job.id);
			expect(response.status).toBe(200);
			const cancelled: Job = (await response.json()) as Job;
			expect(cancelled.status).toBe("cancelled");
			expect(cancelled.finishedAt).toBeDefined();
			// The only slot frees once the runner has dropped the job: nothing writes it after that.
			await follow(app, next.id, hasStatus("completed"));
			expect(await read(app, job.id)).toEqual(cancelled);
			expect(cancelled.processed).toBeLessThan(100);
		},
		FOLLOW_TIMEOUT_MS,
	);

	test("a queued job, once cancelled, never starts", async () => {
		const { app }: Stack = await start({
			concurrency: 1,
			point_delay_ms: LONG_DELAY_MS,
		});
		const running: Job = await submit(app, llhPoints(2));
		const queued: Job = await submit(app, llhPoints(2));
		const after: Job = await submit(app, llhPoints(2));
		await follow(app, running.id, hasStatus("running"));
		expect((await cancel(app, queued.id)).status).toBe(200);
		expect((await cancel(app, running.id)).status).toBe(200);
		// The queue moves past the cancelled job to the one after it.
		await follow(app, after.id, hasStatus("running"));
		const skipped: Job = await read(app, queued.id);
		expect(skipped.status).toBe("cancelled");
		expect(skipped).not.toHaveProperty("startedAt");
	});

	test("a completed job is 409 job-finished with jobStatus completed", async () => {
		const { app }: Stack = await start();
		const job: Job = await submit(app, llhPoints(3));
		await follow(app, job.id, hasStatus("completed"));
		const response: Response = await cancel(app, job.id);
		expect(response.status).toBe(409);
		expect((await response.json()) as ProblemDetails).toMatchObject({
			type: "/api/v1/problems/job-finished",
			status: 409,
			jobStatus: "completed",
		});
	});

	test("a repeated cancel answers 200 with the job unchanged", async () => {
		const { app }: Stack = await start({ point_delay_ms: LONG_DELAY_MS });
		const job: Job = await submit(app, llhPoints(2));
		const first: Response = await cancel(app, job.id);
		expect(first.status).toBe(200);
		const cancelled: Job = (await first.json()) as Job;
		const again: Response = await cancel(app, job.id);
		expect(again.status).toBe(200);
		expect(await again.json()).toEqual(cancelled);
		expect(cancelled.finishedAt).toBeDefined();
	});
});

describe("concurrency", () => {
	test(
		"with one slot, the second job stays queued until the first finishes",
		async () => {
			const { app }: Stack = await start({
				concurrency: 1,
				point_delay_ms: 20,
			});
			const first: Job = await submit(app, llhPoints(10));
			const second: Job = await submit(app, llhPoints(10));
			await waitFor(async (): Promise<boolean> => {
				const [a, b]: Job[] = await Promise.all([
					read(app, first.id),
					read(app, second.id),
				]);
				if (a?.status !== "completed") {
					expect(b?.status).toBe("queued");
				}
				return b?.status === "completed";
			}, FOLLOW_TIMEOUT_MS);
			const [a, b]: Job[] = await Promise.all([
				read(app, first.id),
				read(app, second.id),
			]);
			expect(millisBetween(a?.finishedAt, b?.startedAt)).toBeGreaterThanOrEqual(
				0,
			);
		},
		FOLLOW_TIMEOUT_MS,
	);

	test(
		"two slots run two jobs at once",
		async () => {
			const { app }: Stack = await start({
				concurrency: 2,
				point_delay_ms: LONG_DELAY_MS,
			});
			const jobs: Job[] = [
				await submit(app, llhPoints(1)),
				await submit(app, llhPoints(1)),
				await submit(app, llhPoints(1)),
			];
			await follow(app, jobs[1]?.id ?? "", hasStatus("running"));
			expect((await read(app, jobs[0]?.id ?? "")).status).toBe("running");
			expect((await read(app, jobs[2]?.id ?? "")).status).toBe("queued");
		},
		FOLLOW_TIMEOUT_MS,
	);
});

describe("restart and recovery", () => {
	test("after a restart, a completed job and its result are answered as before", async () => {
		const before: Stack = await start();
		const job: Job = await submit(before.app, llhPoints(5));
		await follow(before.app, job.id, hasStatus("completed"));
		const completed: Job = await read(before.app, job.id);
		const result: unknown = await (
			await send(before.app, "GET", `${JOBS}/${job.id}/result`)
		).json();
		await stop(before);

		const after: Stack = await start();
		expect(await read(after.app, job.id)).toEqual(completed);
		const response: Response = await send(
			after.app,
			"GET",
			`${JOBS}/${job.id}/result`,
		);
		expect(response.status).toBe(200);
		expect(await response.json()).toEqual(result);
	});

	test(
		"at startup a running job becomes failed as interrupted, and a queued one runs to completion",
		async () => {
			const now: Date = new Date();
			const record: Omit<JobRecord, "id" | "status"> = {
				from: "llh",
				to: "ecef",
				origin: null,
				total: 3,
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
			for (const stored of [running, queued]) {
				await database.cradle.jobRepository.insert(stored, llhPoints(3));
			}

			const { app }: Stack = await start();
			const interrupted: Job = await read(app, running.id);
			expect(interrupted).toMatchObject({
				status: "failed",
				error: "interrupted",
			});
			expect(interrupted.finishedAt).toBeDefined();
			const resumed: Job | undefined = (
				await follow(app, queued.id, isFinished)
			).at(-1);
			expect(resumed).toMatchObject({ status: "completed", processed: 3 });
		},
		FOLLOW_TIMEOUT_MS,
	);

	test("a job stopped with the runner is interrupted at the next startup", async () => {
		const before: Stack = await start({ point_delay_ms: LONG_DELAY_MS });
		const job: Job = await submit(before.app, llhPoints(2));
		await follow(before.app, job.id, hasStatus("running"));
		await stop(before);

		const after: Stack = await start();
		expect(await read(after.app, job.id)).toMatchObject({
			status: "failed",
			error: "interrupted",
		});
	});
});

describe("failure", () => {
	// The test configuration logs nothing; the runner's unit tests check the logged cause.
	test("a conversion that throws fails the job with a generic error", async () => {
		const failing: IConversionService = {
			convert: (): ConvertedPoint => {
				throw new Error("projection table secret-sauce missing");
			},
		};
		const { app }: Stack = await start({}, failing);
		const job: Job = await submit(app, llhPoints(2));
		const last: Job | undefined = (await follow(app, job.id, isFinished)).at(
			-1,
		);
		expect(last).toMatchObject({ status: "failed", error: "The job failed." });
		expect(JSON.stringify(last)).not.toContain("secret-sauce");
	});
});
