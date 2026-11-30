import { afterEach, describe, expect, setSystemTime, test } from "bun:test";
import type {
	BatchConversionRequest,
	ConvertedPoint,
	Job,
	JobStatus,
	LlhPoint,
	ProblemDetails,
} from "@location-mcp/contracts";
import type { JobPoint, JobRecord } from "../../../src/entities/job.ts";
import { ProblemError } from "../../../src/problem.ts";
import type { IJobRepository } from "../../../src/repositories/job-repository.ts";
import type { IJobRunner } from "../../../src/services/job-runner.ts";
import type { IJobService } from "../../../src/services/job-service.ts";
import { JobService } from "../../../src/services/job-service.ts";
import type { Published, RecordingEventBus } from "../../support.ts";
import { recordingEventBus, rejectionOf } from "../../support.ts";

const NOW: Date = new Date("2026-03-14T09:26:53.589Z");
const LATER: Date = new Date("2026-03-14T09:27:03.589Z");
const ID: string = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";
const UUID_V7: RegExp =
	/^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const ORIGIN: LlhPoint = { latitude: 48.8584, longitude: 2.2945, height: 35 };

const BATCH: BatchConversionRequest = {
	from: "llh",
	to: "ecef",
	points: [
		{ latitude: 1, longitude: 2, height: 0 },
		{ latitude: 3, longitude: 4, height: 5 },
	],
};

function stored(overrides: Partial<JobRecord> = {}): JobRecord {
	return {
		id: ID,
		status: "queued",
		from: "llh",
		to: "ecef",
		origin: null,
		total: 2,
		processed: 0,
		error: null,
		createdAt: NOW,
		updatedAt: NOW,
		startedAt: null,
		finishedAt: null,
		...overrides,
	};
}

/** One call of the mocks: the method and its arguments. */
type Call = [string, ...unknown[]];

/** A repository answering as the test says; by default it finds nothing and stores everything. */
function repository(
	calls: Call[],
	overrides: Partial<IJobRepository> = {},
): IJobRepository {
	return {
		insert: (job: JobRecord, points: JobPoint[]): Promise<void> => {
			calls.push(["insert", job, points]);
			return Promise.resolve();
		},
		findById: (): Promise<JobRecord | undefined> => Promise.resolve(undefined),
		findResult: (): Promise<ConvertedPoint[] | undefined> =>
			Promise.resolve(undefined),
		findQueuedIds: (): Promise<string[]> => Promise.resolve([]),
		start: (): Promise<undefined> => Promise.resolve(undefined),
		progress: (): Promise<undefined> => Promise.resolve(undefined),
		complete: (): Promise<undefined> => Promise.resolve(undefined),
		fail: (): Promise<undefined> => Promise.resolve(undefined),
		failRunning: (): Promise<JobRecord[]> => Promise.resolve([]),
		cancel: (): Promise<JobRecord | undefined> => Promise.resolve(undefined),
		...overrides,
	};
}

function runner(calls: Call[]): IJobRunner {
	return {
		failInterrupted: (): Promise<void> => Promise.resolve(),
		resumeQueued: (): Promise<void> => Promise.resolve(),
		enqueue: (id: string): void => {
			calls.push(["enqueue", id]);
		},
		abort: (id: string): void => {
			calls.push(["abort", id]);
		},
		stop: (): Promise<void> => Promise.resolve(),
	};
}

interface Service {
	service: IJobService;
	calls: Call[];
	published: Published[];
}

function serviceWith(overrides: Partial<IJobRepository> = {}): Service {
	const calls: Call[] = [];
	const { eventBus, published }: RecordingEventBus = recordingEventBus();
	return {
		service: new JobService({
			jobRepository: repository(calls, overrides),
			jobRunner: runner(calls),
			eventBus,
		}),
		calls,
		published,
	};
}

function finding(record: JobRecord): Partial<IJobRepository> {
	return {
		findById: (): Promise<JobRecord | undefined> => Promise.resolve(record),
	};
}

async function problemOf(promise: Promise<unknown>): Promise<ProblemDetails> {
	const error: unknown = await rejectionOf(promise);
	expect(error).toBeInstanceOf(ProblemError);
	return (error as ProblemError).problem;
}

afterEach((): void => {
	setSystemTime();
});

describe("submit", () => {
	test("stores a queued job with a UUIDv7 id and its points, then queues it, publishing nothing", async () => {
		setSystemTime(NOW);
		const { service, calls, published }: Service = serviceWith();
		const job: Job = await service.submit(BATCH);
		expect(job.id).toMatch(UUID_V7);
		expect(job).toEqual({
			id: job.id,
			status: "queued",
			from: "llh",
			to: "ecef",
			total: 2,
			processed: 0,
			createdAt: NOW.toISOString(),
			updatedAt: NOW.toISOString(),
		});
		expect(calls).toEqual([
			["insert", stored({ id: job.id }), BATCH.points],
			["enqueue", job.id],
		]);
		expect(published).toEqual([]);
	});

	test("keeps the origin", async () => {
		const { service, calls }: Service = serviceWith();
		const job: Job = await service.submit({
			...BATCH,
			to: "enu",
			origin: ORIGIN,
		});
		expect(job.origin).toEqual(ORIGIN);
		expect((calls[0]?.[1] as JobRecord).origin).toEqual(ORIGIN);
	});

	test("does not queue a job it could not store", async () => {
		const failure: Error = new Error("connection lost");
		const { service, calls }: Service = serviceWith({
			insert: (): Promise<void> => Promise.reject(failure),
		});
		expect(await rejectionOf(service.submit(BATCH))).toBe(failure);
		expect(calls).toEqual([]);
	});
});

describe("get", () => {
	test("answers the job with the members that apply", async () => {
		const record: JobRecord = stored({
			status: "failed",
			to: "enu",
			origin: ORIGIN,
			processed: 1,
			error: "interrupted",
			updatedAt: LATER,
			startedAt: NOW,
			finishedAt: LATER,
		});
		expect(await serviceWith(finding(record)).service.get(ID)).toEqual({
			id: ID,
			status: "failed",
			from: "llh",
			to: "enu",
			origin: ORIGIN,
			total: 2,
			processed: 1,
			createdAt: NOW.toISOString(),
			updatedAt: LATER.toISOString(),
			startedAt: NOW.toISOString(),
			finishedAt: LATER.toISOString(),
			error: "interrupted",
		});
	});

	test("answers an unknown id with 404", async () => {
		expect(await problemOf(serviceWith().service.get(ID))).toEqual({
			type: "about:blank",
			title: "Not Found",
			status: 404,
			detail: "No job has this id.",
		});
	});
});

describe("result", () => {
	test("answers the points of a completed job", async () => {
		const points: ConvertedPoint[] = [{ x: 1, y: 2, z: 3 }];
		const { service }: Service = serviceWith({
			findResult: (): Promise<ConvertedPoint[] | undefined> =>
				Promise.resolve(points),
		});
		expect(await service.result(ID)).toEqual({ points });
	});

	test("answers a job without a result with 409 job-not-completed and its status", async () => {
		for (const status of [
			"queued",
			"running",
			"failed",
			"cancelled",
		] as const) {
			expect(
				await problemOf(
					serviceWith(finding(stored({ status }))).service.result(ID),
				),
			).toMatchObject({
				type: "/api/v1/problems/job-not-completed",
				title: "Job Not Completed",
				status: 409,
				jobStatus: status,
			});
		}
	});

	test("answers an unknown id with 404", async () => {
		expect((await problemOf(serviceWith().service.result(ID))).status).toBe(
			404,
		);
	});
});

describe("cancel", () => {
	test("answers the job the repository cancelled, publishes job.cancelled with it and aborts its run", async () => {
		const cancelled: JobRecord = stored({
			status: "cancelled",
			updatedAt: LATER,
			finishedAt: LATER,
		});
		const { service, calls, published }: Service = serviceWith({
			cancel: (id: string): Promise<JobRecord | undefined> => {
				calls.push(["cancel", id]);
				return Promise.resolve(cancelled);
			},
		});
		const job: Job = await service.cancel(ID);
		expect(job).toMatchObject({
			status: "cancelled",
			finishedAt: LATER.toISOString(),
		});
		expect(calls).toEqual([
			["cancel", ID],
			["abort", ID],
		]);
		expect(published).toEqual([["job.cancelled", job]]);
	});

	test("answers a job cancelled before as it is, without an abort or an event", async () => {
		const record: JobRecord = stored({
			status: "cancelled",
			updatedAt: NOW,
			finishedAt: NOW,
		});
		const { service, calls, published }: Service = serviceWith(finding(record));
		expect(await service.cancel(ID)).toMatchObject({
			status: "cancelled",
			finishedAt: NOW.toISOString(),
		});
		expect(calls).toEqual([]);
		expect(published).toEqual([]);
	});

	test("answers a completed or failed job with 409 job-finished and its status", async () => {
		// Completed covers the race a completion won: the cancellation found no job to cancel.
		for (const status of [
			"completed",
			"failed",
		] as const satisfies JobStatus[]) {
			const { service, calls, published }: Service = serviceWith(
				finding(stored({ status })),
			);
			expect(await problemOf(service.cancel(ID))).toMatchObject({
				type: "/api/v1/problems/job-finished",
				title: "Job Finished",
				status: 409,
				jobStatus: status,
			});
			expect(calls).toEqual([]);
			expect(published).toEqual([]);
		}
	});

	test("answers an unknown id with 404", async () => {
		expect((await problemOf(serviceWith().service.cancel(ID))).status).toBe(
			404,
		);
	});
});
