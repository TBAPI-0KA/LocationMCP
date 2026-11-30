import { afterEach, describe, expect, setSystemTime, test } from "bun:test";
import type {
	ConversionRequest,
	ConvertedPoint,
	JobStatus,
	LlhPoint,
} from "@location-mcp/contracts";
import type { JobsConfig } from "../../../src/config.ts";
import type { JobRecord, JobRow } from "../../../src/entities/job.ts";
import type {
	IJobRepository,
	JobInput,
} from "../../../src/repositories/job-repository.ts";
import type { IConversionService } from "../../../src/services/conversion-service.ts";
import type { IJobRunner } from "../../../src/services/job-runner.ts";
import {
	FAILED_ERROR,
	INTERRUPTED_ERROR,
	JobRunner,
} from "../../../src/services/job-runner.ts";
import type { TestContainer } from "../../support.ts";
import { BASE_CONFIG, createTestContainer, waitFor } from "../../support.ts";

const NOW: Date = new Date("2026-03-14T09:26:53.589Z");
const ORIGIN: LlhPoint = { latitude: 48.8584, longitude: 2.2945, height: 35 };
/** Far longer than any test may take: only an abort ends it. */
const LONG_DELAY_MS: number = 60_000;
/** The deadline for what an abort settles at once. */
const PROMPTLY_MS: number = 1000;

/** A write of the runner: the method, the job and what it wrote. */
type Write = [string, string, ...unknown[]];

interface FakeRepository {
	repository: IJobRepository;
	rows: Map<string, JobRow>;
	/** The ids of the jobs the runner started, in order. */
	started: string[];
	writes: Write[];
}

/** Jobs in memory, changed under the conditions of the real repository. */
function fakeRepository(...jobs: JobRow[]): FakeRepository {
	const rows: Map<string, JobRow> = new Map<string, JobRow>(
		jobs.map((job: JobRow): [string, JobRow] => [job.id, job]),
	);
	const started: string[] = [];
	const writes: Write[] = [];
	function change(
		id: string,
		statuses: JobStatus[],
		patch: Partial<JobRow>,
	): boolean {
		const row: JobRow | undefined = rows.get(id);
		if (row === undefined || !statuses.includes(row.status)) {
			return false;
		}
		rows.set(id, { ...row, ...patch });
		return true;
	}
	const repository: IJobRepository = {
		insert: (job: JobRecord): Promise<void> => {
			rows.set(job.id, { ...job, points: [], result: null });
			return Promise.resolve();
		},
		findById: (id: string): Promise<JobRecord | undefined> =>
			Promise.resolve(rows.get(id)),
		findResult: (id: string): Promise<ConvertedPoint[] | undefined> =>
			Promise.resolve(rows.get(id)?.result ?? undefined),
		findQueuedIds: (): Promise<string[]> =>
			Promise.resolve(
				[...rows.values()]
					.filter((row: JobRow): boolean => row.status === "queued")
					.map((row: JobRow): string => row.id)
					.sort(),
			),
		start: (id: string, now: Date): Promise<JobInput | undefined> => {
			const row: JobRow | undefined = rows.get(id);
			if (
				row === undefined ||
				!change(id, ["queued"], {
					status: "running",
					startedAt: now,
					updatedAt: now,
				})
			) {
				return Promise.resolve(undefined);
			}
			started.push(id);
			return Promise.resolve({
				from: row.from,
				to: row.to,
				origin: row.origin ?? undefined,
				points: row.points,
			});
		},
		progress: (id: string, processed: number, now: Date): Promise<boolean> => {
			writes.push(["progress", id, processed]);
			return Promise.resolve(
				change(id, ["running"], { processed, updatedAt: now }),
			);
		},
		complete: (
			id: string,
			result: ConvertedPoint[],
			now: Date,
		): Promise<boolean> => {
			writes.push(["complete", id]);
			return Promise.resolve(
				change(id, ["running"], {
					status: "completed",
					result,
					processed: result.length,
					finishedAt: now,
					updatedAt: now,
				}),
			);
		},
		fail: (id: string, error: string, now: Date): Promise<boolean> => {
			writes.push(["fail", id, error]);
			return Promise.resolve(
				change(id, ["running"], {
					status: "failed",
					error,
					finishedAt: now,
					updatedAt: now,
				}),
			);
		},
		failRunning: (error: string, now: Date): Promise<void> => {
			for (const id of rows.keys()) {
				change(id, ["running"], {
					status: "failed",
					error,
					finishedAt: now,
					updatedAt: now,
				});
			}
			return Promise.resolve();
		},
		cancel: (id: string, now: Date): Promise<JobRecord | undefined> =>
			Promise.resolve(
				change(id, ["queued", "running"], {
					status: "cancelled",
					finishedAt: now,
					updatedAt: now,
				})
					? rows.get(id)
					: undefined,
			),
	};
	return { repository, rows, started, writes };
}

let sequence: number = 0;

/** A queued job converting LLH points to ECEF; the ids grow with each call. */
function queuedJob(points: number, overrides: Partial<JobRow> = {}): JobRow {
	sequence += 1;
	return {
		id: `0197f3a2-6c1e-7b52-9d4a-${String(sequence).padStart(12, "0")}`,
		status: "queued",
		from: "llh",
		to: "ecef",
		origin: null,
		points: Array.from(
			{ length: points },
			(_: unknown, index: number): LlhPoint => ({
				latitude: index,
				longitude: 0,
				height: 0,
			}),
		),
		result: null,
		total: points,
		processed: 0,
		error: null,
		createdAt: NOW,
		updatedAt: NOW,
		startedAt: null,
		finishedAt: null,
		...overrides,
	};
}

interface RecordingConversion {
	conversionService: IConversionService;
	requests: ConversionRequest[];
}

/** Answers each point as it is, after the action; records the requests. */
function recordingConversion(
	action: (request: ConversionRequest) => void = (): void => undefined,
): RecordingConversion {
	const requests: ConversionRequest[] = [];
	return {
		conversionService: {
			convert: (request: ConversionRequest): ConvertedPoint => {
				requests.push(request);
				action(request);
				return request.point;
			},
		},
		requests,
	};
}

interface Runner {
	runner: IJobRunner;
	logs: Record<string, unknown>[];
}

const runners: IJobRunner[] = [];

function runnerWith(
	repository: IJobRepository,
	jobs: Partial<JobsConfig> = {},
	conversionService: IConversionService = recordingConversion()
		.conversionService,
): Runner {
	const { container, logs }: TestContainer = createTestContainer();
	const runner: IJobRunner = new JobRunner({
		jobRepository: repository,
		conversionService,
		logger: container.cradle.logger,
		config: { ...BASE_CONFIG, jobs: { ...BASE_CONFIG.jobs, ...jobs } },
	});
	runners.push(runner);
	return { runner, logs };
}

function statusOf(fake: FakeRepository, id: string): JobStatus | undefined {
	return fake.rows.get(id)?.status;
}

function writesOf(fake: FakeRepository, id: string): Write[] {
	return fake.writes.filter((write: Write): boolean => write[1] === id);
}

afterEach(async (): Promise<void> => {
	setSystemTime();
	await Promise.all(
		runners.splice(0).map((runner: IJobRunner): Promise<void> => runner.stop()),
	);
});

describe("a job", () => {
	test("converts every point in order and completes with the result", async () => {
		const job: JobRow = queuedJob(3, { to: "enu", origin: ORIGIN });
		const fake: FakeRepository = fakeRepository(job);
		const { conversionService, requests }: RecordingConversion =
			recordingConversion();
		const { runner }: Runner = runnerWith(
			fake.repository,
			{},
			conversionService,
		);
		runner.enqueue(job.id);
		await waitFor((): boolean => statusOf(fake, job.id) === "completed");
		expect(requests).toEqual(
			job.points.map(
				(point: JobRow["points"][number]): ConversionRequest =>
					({
						from: "llh",
						to: "enu",
						origin: ORIGIN,
						point,
					}) as ConversionRequest,
			),
		);
		const row: JobRow | undefined = fake.rows.get(job.id);
		expect(row?.result).toEqual(job.points);
		expect(row?.processed).toBe(3);
		expect(row?.startedAt).toBeInstanceOf(Date);
		expect(row?.finishedAt).toBeInstanceOf(Date);
		expect(writesOf(fake, job.id)).toEqual([["complete", job.id]]);
	});

	test("writes the progress whenever the interval has passed since the last write", async () => {
		setSystemTime(NOW);
		const job: JobRow = queuedJob(10);
		const fake: FakeRepository = fakeRepository(job);
		// Each point takes 30 ms of the mocked clock.
		const { conversionService }: RecordingConversion = recordingConversion(
			(): void => {
				setSystemTime(new Date(Date.now() + 30));
			},
		);
		const { runner }: Runner = runnerWith(
			fake.repository,
			{ progress_interval_ms: 100 },
			conversionService,
		);
		runner.enqueue(job.id);
		await waitFor((): boolean => statusOf(fake, job.id) === "completed");
		// 120 ms after the start, 120 ms after that; the last point completes the job instead.
		expect(writesOf(fake, job.id)).toEqual([
			["progress", job.id, 4],
			["progress", job.id, 8],
			["complete", job.id],
		]);
		expect(fake.rows.get(job.id)?.processed).toBe(10);
	});

	test("fails with a generic error when a conversion throws, and logs the cause", async () => {
		const job: JobRow = queuedJob(3);
		const fake: FakeRepository = fakeRepository(job);
		const { runner, logs }: Runner = runnerWith(
			fake.repository,
			{},
			recordingConversion((request: ConversionRequest): void => {
				if ((request.point as LlhPoint).latitude === 1) {
					throw new Error("point 1 broke the secret-sauce");
				}
			}).conversionService,
		);
		runner.enqueue(job.id);
		await waitFor((): boolean => statusOf(fake, job.id) === "failed");
		const row: JobRow | undefined = fake.rows.get(job.id);
		expect(row?.error).toBe(FAILED_ERROR);
		expect(row?.error).not.toContain("secret-sauce");
		expect(row?.finishedAt).toBeInstanceOf(Date);
		const logged: Record<string, unknown> | undefined = logs.find(
			(line: Record<string, unknown>): boolean => line["msg"] === "Job failed",
		);
		expect(JSON.stringify(logged)).toContain("secret-sauce");
		expect(logged?.["jobId"]).toBe(job.id);
	});
});

describe("slots", () => {
	test("run at most `concurrency` jobs at once, starting queued ones in submission order", async () => {
		const jobs: JobRow[] = [
			queuedJob(1),
			queuedJob(1),
			queuedJob(1),
			queuedJob(1),
		];
		const fake: FakeRepository = fakeRepository(...jobs);
		const gates: Map<string, () => void> = new Map<string, () => void>();
		const { runner }: Runner = runnerWith(
			{
				...fake.repository,
				// A job holds its slot until the test lets it complete.
				complete: async (
					id: string,
					result: ConvertedPoint[],
					now: Date,
				): Promise<boolean> => {
					await new Promise<void>((resolve: () => void): void => {
						gates.set(id, resolve);
					});
					return await fake.repository.complete(id, result, now);
				},
			},
			{ concurrency: 2 },
		);
		const ids: string[] = jobs.map((job: JobRow): string => job.id);
		// Submitted out of id order: the queue keeps the order of submission.
		const submitted: string[] = [ids[2], ids[0], ids[3], ids[1]].map(
			(id: string | undefined): string => id ?? "",
		);
		for (const id of submitted) {
			runner.enqueue(id);
		}
		await waitFor((): boolean => gates.size === 2);
		expect(fake.started).toEqual(submitted.slice(0, 2));
		expect(statusOf(fake, submitted[2] ?? "")).toBe("queued");

		gates.get(submitted[1] ?? "")?.();
		await waitFor((): boolean => fake.started.length === 3);
		expect(fake.started).toEqual(submitted.slice(0, 3));
		expect(statusOf(fake, submitted[1] ?? "")).toBe("completed");

		gates.get(submitted[0] ?? "")?.();
		await waitFor((): boolean => fake.started.length === 4);
		expect(fake.started).toEqual(submitted);
		for (const id of submitted) {
			await waitFor((): boolean => gates.has(id));
			gates.get(id)?.();
		}
		await waitFor((): boolean =>
			ids.every((id: string): boolean => statusOf(fake, id) === "completed"),
		);
	});

	test("skip a job cancelled while it was queued", async () => {
		const cancelled: JobRow = queuedJob(2, { status: "cancelled" });
		const next: JobRow = queuedJob(2);
		const fake: FakeRepository = fakeRepository(cancelled, next);
		const { conversionService, requests }: RecordingConversion =
			recordingConversion();
		const { runner }: Runner = runnerWith(
			fake.repository,
			{ concurrency: 1 },
			conversionService,
		);
		runner.enqueue(cancelled.id);
		runner.enqueue(next.id);
		await waitFor((): boolean => statusOf(fake, next.id) === "completed");
		expect(fake.started).toEqual([next.id]);
		expect(requests).toHaveLength(2);
		expect(fake.rows.get(cancelled.id)).toEqual(cancelled);
	});
});

describe("cancellation", () => {
	test("an abort ends the delay at once, and the job is dropped without a write", async () => {
		const job: JobRow = queuedJob(5);
		const next: JobRow = queuedJob(5);
		const fake: FakeRepository = fakeRepository(job, next);
		const { conversionService, requests }: RecordingConversion =
			recordingConversion();
		const { runner }: Runner = runnerWith(
			fake.repository,
			{ concurrency: 1, point_delay_ms: LONG_DELAY_MS },
			conversionService,
		);
		runner.enqueue(job.id);
		runner.enqueue(next.id);
		await waitFor((): boolean => statusOf(fake, job.id) === "running");

		// What the job service does: the conditional update, then the abort.
		await fake.repository.cancel(job.id, new Date());
		runner.abort(job.id);

		// The one slot frees long before the delay could end.
		await waitFor(
			(): boolean => statusOf(fake, next.id) === "running",
			PROMPTLY_MS,
		);
		expect(requests).toEqual([]);
		expect(writesOf(fake, job.id)).toEqual([]);
		expect(fake.rows.get(job.id)).toMatchObject({
			status: "cancelled",
			processed: 0,
		});
	});

	test("a progress write that finds the job no longer running ends it without a write", async () => {
		setSystemTime(NOW);
		const job: JobRow = queuedJob(10);
		const fake: FakeRepository = fakeRepository(job);
		const { conversionService, requests }: RecordingConversion =
			recordingConversion((): void => {
				setSystemTime(new Date(Date.now() + 30));
			});
		const { runner }: Runner = runnerWith(
			{
				...fake.repository,
				// A cancellation got there first.
				progress: async (
					id: string,
					processed: number,
					now: Date,
				): Promise<boolean> => {
					await fake.repository.cancel(id, now);
					return await fake.repository.progress(id, processed, now);
				},
			},
			{ progress_interval_ms: 100 },
			conversionService,
		);
		runner.enqueue(job.id);
		await waitFor((): boolean => fake.writes.length === 1);
		await runner.stop();
		expect(requests).toHaveLength(4);
		expect(writesOf(fake, job.id)).toEqual([["progress", job.id, 4]]);
		expect(statusOf(fake, job.id)).toBe("cancelled");
	});

	test("a completion that loses to a cancellation writes nothing more and logs nothing", async () => {
		const job: JobRow = queuedJob(3);
		const next: JobRow = queuedJob(1);
		const fake: FakeRepository = fakeRepository(job, next);
		const { runner, logs }: Runner = runnerWith(
			{
				...fake.repository,
				complete: async (
					id: string,
					result: ConvertedPoint[],
					now: Date,
				): Promise<boolean> => {
					if (id === job.id) {
						await fake.repository.cancel(id, now);
					}
					return await fake.repository.complete(id, result, now);
				},
			},
			{ concurrency: 1 },
		);
		runner.enqueue(job.id);
		runner.enqueue(next.id);
		await waitFor((): boolean => statusOf(fake, next.id) === "completed");
		expect(writesOf(fake, job.id)).toEqual([["complete", job.id]]);
		expect(fake.rows.get(job.id)).toMatchObject({
			status: "cancelled",
			result: null,
			processed: 0,
		});
		expect(
			logs.filter(
				(line: Record<string, unknown>): boolean => line["level"] === 50,
			),
		).toEqual([]);
	});

	test("an abort of a job that does not run changes nothing", async () => {
		const job: JobRow = queuedJob(1);
		const fake: FakeRepository = fakeRepository(job);
		const { runner }: Runner = runnerWith(fake.repository);
		runner.abort(job.id);
		runner.enqueue(job.id);
		await waitFor((): boolean => statusOf(fake, job.id) === "completed");
	});
});

describe("recover", () => {
	test("fails the running jobs as interrupted and queues the queued ones in id order", async () => {
		const running: JobRow = queuedJob(2, {
			status: "running",
			startedAt: NOW,
		});
		const first: JobRow = queuedJob(1);
		const second: JobRow = queuedJob(1);
		const finished: JobRow = queuedJob(1, { status: "completed" });
		// Stored in another order than their ids.
		const fake: FakeRepository = fakeRepository(
			second,
			finished,
			running,
			first,
		);
		const { runner }: Runner = runnerWith(fake.repository, { concurrency: 1 });
		await runner.recover();
		expect(fake.rows.get(running.id)).toMatchObject({
			status: "failed",
			error: INTERRUPTED_ERROR,
		});
		expect(fake.rows.get(running.id)?.finishedAt).toBeInstanceOf(Date);
		await waitFor((): boolean => statusOf(fake, second.id) === "completed");
		expect(fake.started).toEqual([first.id, second.id]);
		expect(fake.rows.get(finished.id)).toEqual(finished);
	});
});

describe("stop", () => {
	test("aborts the running jobs at once, leaves their rows running and refuses new work", async () => {
		const job: JobRow = queuedJob(5);
		const waiting: JobRow = queuedJob(5);
		const later: JobRow = queuedJob(5);
		const fake: FakeRepository = fakeRepository(job, waiting, later);
		const { runner }: Runner = runnerWith(fake.repository, {
			concurrency: 1,
			point_delay_ms: LONG_DELAY_MS,
		});
		runner.enqueue(job.id);
		runner.enqueue(waiting.id);
		await waitFor((): boolean => statusOf(fake, job.id) === "running");

		let timer: Timer | undefined;
		const deadline: Promise<"deadline"> = new Promise<"deadline">(
			(resolve: (value: "deadline") => void): void => {
				timer = setTimeout((): void => {
					resolve("deadline");
				}, PROMPTLY_MS);
			},
		);
		try {
			expect(
				await Promise.race([
					runner.stop().then((): "stopped" => "stopped"),
					deadline,
				]),
			).toBe("stopped");
		} finally {
			clearTimeout(timer);
		}
		runner.enqueue(later.id);
		expect(fake.started).toEqual([job.id]);
		expect(fake.writes).toEqual([]);
		expect(statusOf(fake, job.id)).toBe("running");
		expect(statusOf(fake, waiting.id)).toBe("queued");
		expect(statusOf(fake, later.id)).toBe("queued");
	});

	test("a failure that cannot be stored is logged, and the slot frees", async () => {
		const job: JobRow = queuedJob(1);
		const next: JobRow = queuedJob(1);
		const fake: FakeRepository = fakeRepository(job, next);
		const { runner, logs }: Runner = runnerWith(
			{
				...fake.repository,
				complete: (
					id: string,
					result: ConvertedPoint[],
					now: Date,
				): Promise<boolean> =>
					id === job.id
						? Promise.reject(new Error("connection lost"))
						: fake.repository.complete(id, result, now),
				fail: (): Promise<boolean> =>
					Promise.reject(new Error("connection still lost")),
			},
			{ concurrency: 1 },
		);
		runner.enqueue(job.id);
		runner.enqueue(next.id);
		await waitFor((): boolean => statusOf(fake, next.id) === "completed");
		expect(statusOf(fake, job.id)).toBe("running");
		expect(
			logs
				.filter(
					(line: Record<string, unknown>): boolean => line["level"] === 50,
				)
				.map((line: Record<string, unknown>): unknown => line["msg"]),
		).toEqual(["Job failed", "Job failure not stored"]);
	});
});
