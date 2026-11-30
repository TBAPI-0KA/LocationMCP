import {
	afterAll,
	beforeAll,
	beforeEach,
	describe,
	expect,
	test,
} from "bun:test";
import type { ConvertedPoint, LlhPoint } from "@location-mcp/contracts";
import type { AwilixContainer } from "awilix";
import type { Cradle } from "../../../src/container.ts";
import type { JobPoint, JobRecord } from "../../../src/entities/job.ts";
import type {
	IJobRepository,
	JobInput,
} from "../../../src/repositories/job-repository.ts";
import { emptyTables, migratedContainer } from "../support.ts";

const CREATED: Date = new Date("2026-03-14T09:26:53.589Z");
const LATER: Date = new Date("2026-03-14T09:27:03.001Z");
const ORIGIN: LlhPoint = {
	latitude: 48.85837009130716,
	longitude: 2.2944813,
	height: 35.25,
};
const POINTS: JobPoint[] = [
	{ latitude: 1.123456789012345, longitude: -2.5, height: 0 },
	{ latitude: -89.999999999, longitude: 180, height: 1e9 },
];
const RESULT: ConvertedPoint[] = [
	{ east: 0.000001, north: -1234.5678, up: 98.7 },
	{ east: 1, north: 2, up: 3 },
];

let container: AwilixContainer<Cradle>;
let repository: IJobRepository;

beforeAll(async (): Promise<void> => {
	container = await migratedContainer();
	repository = container.cradle.jobRepository;
});

beforeEach(async (): Promise<void> => {
	await emptyTables(container.cradle.dataSource);
});

afterAll(async (): Promise<void> => {
	await container.dispose();
});

function job(overrides: Partial<JobRecord> = {}): JobRecord {
	return {
		id: Bun.randomUUIDv7(),
		status: "queued",
		from: "llh",
		to: "enu",
		origin: ORIGIN,
		total: POINTS.length,
		processed: 0,
		error: null,
		createdAt: CREATED,
		updatedAt: CREATED,
		startedAt: null,
		finishedAt: null,
		...overrides,
	};
}

async function inserted(
	overrides: Partial<JobRecord> = {},
): Promise<JobRecord> {
	const record: JobRecord = job(overrides);
	await repository.insert(record, POINTS);
	return record;
}

async function stored(id: string): Promise<JobRecord | undefined> {
	return await repository.findById(id);
}

describe("insert and findById", () => {
	test("store and read every column as it was, without the points", async () => {
		const record: JobRecord = job({
			status: "failed",
			processed: 1,
			error: "interrupted",
			updatedAt: LATER,
			startedAt: CREATED,
			finishedAt: LATER,
		});
		await repository.insert(record, POINTS);
		const found: JobRecord | undefined = await stored(record.id);
		expect(found).toEqual(record);
		expect(found).not.toHaveProperty("points");
		expect(found).not.toHaveProperty("result");
	});

	test("store a job without origin", async () => {
		const record: JobRecord = await inserted({ to: "ecef", origin: null });
		expect(await stored(record.id)).toEqual(record);
	});

	test("find nothing for an unknown id", async () => {
		expect(await stored(Bun.randomUUIDv7())).toBeUndefined();
	});
});

describe("start", () => {
	test("makes a queued job running and answers its input as submitted", async () => {
		const record: JobRecord = await inserted();
		const input: JobInput | undefined = await repository.start(
			record.id,
			LATER,
		);
		expect(input).toEqual({
			from: "llh",
			to: "enu",
			origin: ORIGIN,
			points: POINTS,
		});
		expect(await stored(record.id)).toEqual({
			...record,
			status: "running",
			startedAt: LATER,
			updatedAt: LATER,
		});
	});

	test("answers no origin for a job without one", async () => {
		const record: JobRecord = await inserted({ to: "ecef", origin: null });
		expect((await repository.start(record.id, LATER))?.origin).toBeUndefined();
	});

	test("finds a job that is not queued, or none, not startable", async () => {
		const running: JobRecord = await inserted({ status: "running" });
		const cancelled: JobRecord = await inserted({ status: "cancelled" });
		for (const id of [running.id, cancelled.id, Bun.randomUUIDv7()]) {
			expect(await repository.start(id, LATER)).toBeUndefined();
		}
		expect(await stored(running.id)).toEqual(running);
		expect(await stored(cancelled.id)).toEqual(cancelled);
	});
});

describe("the writes of the runner", () => {
	test("progress applies to a running job only, and answers it as stored", async () => {
		const running: JobRecord = await inserted({ status: "running" });
		const queued: JobRecord = await inserted();
		const progressed: JobRecord | undefined = await repository.progress(
			running.id,
			1,
			LATER,
		);
		expect(progressed).toEqual({ ...running, processed: 1, updatedAt: LATER });
		expect(await stored(running.id)).toEqual(progressed);
		expect(await repository.progress(queued.id, 1, LATER)).toBeUndefined();
		expect(await stored(queued.id)).toEqual(queued);
	});

	test("complete stores the result with every point processed, for a running job only", async () => {
		const running: JobRecord = await inserted({ status: "running" });
		expect(await repository.findResult(running.id)).toBeUndefined();
		const completed: JobRecord | undefined = await repository.complete(
			running.id,
			RESULT,
			LATER,
		);
		expect(completed).toEqual({
			...running,
			status: "completed",
			processed: RESULT.length,
			updatedAt: LATER,
			finishedAt: LATER,
		});
		expect(completed).not.toHaveProperty("result");
		expect(await stored(running.id)).toEqual(completed);
		expect(await repository.findResult(running.id)).toEqual(RESULT);
		expect(
			await repository.complete(running.id, RESULT, LATER),
		).toBeUndefined();
	});

	test("fail stores the error, for a queued or running job only", async () => {
		for (const status of ["queued", "running"] as const) {
			const record: JobRecord = await inserted({ status });
			const failed: JobRecord | undefined = await repository.fail(
				record.id,
				"The job failed.",
				LATER,
			);
			expect(failed).toEqual({
				...record,
				status: "failed",
				error: "The job failed.",
				updatedAt: LATER,
				finishedAt: LATER,
			});
			expect(await stored(record.id)).toEqual(failed);
		}
		const completed: JobRecord = await inserted({
			status: "completed",
			finishedAt: CREATED,
		});
		expect(
			await repository.fail(completed.id, "The job failed.", LATER),
		).toBeUndefined();
		expect(await stored(completed.id)).toEqual(completed);
	});

	test("failRunning fails every running job and nothing else, and answers them in id order", async () => {
		const running: JobRecord[] = [
			await inserted({ status: "running" }),
			await inserted({ status: "running" }),
		];
		const others: JobRecord[] = [
			await inserted(),
			await inserted({ status: "completed" }),
		];
		const expected: JobRecord[] = running.map(
			(record: JobRecord): JobRecord => ({
				...record,
				status: "failed",
				error: "interrupted",
				updatedAt: LATER,
				finishedAt: LATER,
			}),
		);
		expect(await repository.failRunning("interrupted", LATER)).toEqual(
			expected,
		);
		for (const record of expected) {
			expect(await stored(record.id)).toEqual(record);
		}
		for (const record of others) {
			expect(await stored(record.id)).toEqual(record);
		}
	});
});

describe("queries", () => {
	test("findQueuedIds lists the queued jobs only, in id order", async () => {
		const first: JobRecord = job();
		const second: JobRecord = job();
		const running: JobRecord = job({ status: "running" });
		for (const record of [second, running, first]) {
			await repository.insert(record, POINTS);
		}
		expect(await repository.findQueuedIds()).toEqual([first.id, second.id]);
	});

	test("findResult answers nothing for a job that has not completed or does not exist", async () => {
		const queued: JobRecord = await inserted();
		expect(await repository.findResult(queued.id)).toBeUndefined();
		expect(await repository.findResult(Bun.randomUUIDv7())).toBeUndefined();
	});
});

describe("cancel", () => {
	test("cancels a queued or a running job and answers it", async () => {
		for (const status of ["queued", "running"] as const) {
			const record: JobRecord = await inserted({ status });
			expect(await repository.cancel(record.id, LATER)).toEqual({
				...record,
				status: "cancelled",
				updatedAt: LATER,
				finishedAt: LATER,
			});
		}
	});

	test("finds a finished job, or none, not cancellable, and leaves it", async () => {
		for (const status of ["completed", "failed", "cancelled"] as const) {
			const record: JobRecord = await inserted({
				status,
				finishedAt: CREATED,
			});
			expect(await repository.cancel(record.id, LATER)).toBeUndefined();
			expect(await stored(record.id)).toEqual(record);
		}
		expect(await repository.cancel(Bun.randomUUIDv7(), LATER)).toBeUndefined();
	});

	// Twenty rounds of two racing transactions take seconds, past the default 5 s on a busy machine.
	test("of a completion and a cancellation at once, exactly one takes effect", async () => {
		for (let round: number = 0; round < 20; round++) {
			const record: JobRecord = await inserted({ status: "running" });
			const [completed, cancelled]: [
				JobRecord | undefined,
				JobRecord | undefined,
			] = await Promise.all([
				repository.complete(record.id, RESULT, LATER),
				repository.cancel(record.id, LATER),
			]);
			expect(completed === undefined).toBe(cancelled !== undefined);
			const after: JobRecord | undefined = await stored(record.id);
			expect(after).toEqual(completed ?? cancelled);
			expect(after?.status).toBe(
				completed === undefined ? "cancelled" : "completed",
			);
			expect(await repository.findResult(record.id)).toEqual(
				completed === undefined ? undefined : RESULT,
			);
		}
	}, 30_000);

	test("after a cancellation the runner's writes find no running job", async () => {
		const record: JobRecord = await inserted({ status: "running" });
		await repository.cancel(record.id, LATER);
		expect(await repository.progress(record.id, 1, LATER)).toBeUndefined();
		expect(await repository.complete(record.id, RESULT, LATER)).toBeUndefined();
		expect(
			await repository.fail(record.id, "The job failed.", LATER),
		).toBeUndefined();
		expect(await stored(record.id)).toMatchObject({
			status: "cancelled",
			processed: 0,
		});
		expect(await repository.findResult(record.id)).toBeUndefined();
	});
});
