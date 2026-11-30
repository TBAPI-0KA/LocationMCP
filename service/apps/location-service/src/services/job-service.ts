import type {
	BatchConversionRequest,
	ConvertedPoint,
	Job,
	JobFinishedProblem,
	JobNotCompletedProblem,
	JobResult,
	JobStatus,
	ProblemDetails,
} from "@location-mcp/contracts";
import { PROBLEM_TITLES, PROBLEM_TYPES } from "@location-mcp/contracts";
import type { Cradle } from "../container.ts";
import type { JobRecord } from "../entities/job.ts";
import { ProblemError, toProblem } from "../problem.ts";
import type { IJobRepository } from "../repositories/job-repository.ts";
import type { IEventBus } from "./event-bus.ts";
import type { IJobRunner } from "./job-runner.ts";

/**
 * Batch conversion jobs. Rejects with ProblemError for what the client must see: 404 for an id no
 * job has, 409 `job-not-completed` for the result of a job that has none, 409 `job-finished` for
 * the cancellation of a completed or failed job; both conflicts carry the job's status. Publishes
 * a cancellation once it is stored; the runner publishes the rest.
 */
export interface IJobService {
	/** Stores the batch as a queued job and hands it to the runner. */
	submit(request: BatchConversionRequest): Promise<Job>;
	get(id: string): Promise<Job>;
	/** The converted points of a completed job, in input order. */
	result(id: string): Promise<JobResult>;
	/** Cancels a queued or running job; a job cancelled before is answered as it is. */
	cancel(id: string): Promise<Job>;
}

const NOT_FOUND: ProblemDetails = toProblem(404, "No job has this id.");

function notCompleted(jobStatus: JobStatus): JobNotCompletedProblem {
	return {
		type: PROBLEM_TYPES.jobNotCompleted,
		title: PROBLEM_TITLES.jobNotCompleted,
		status: 409,
		detail: "Only a completed job has a result.",
		jobStatus,
	};
}

function finished(jobStatus: JobStatus): JobFinishedProblem {
	return {
		type: PROBLEM_TYPES.jobFinished,
		title: PROBLEM_TITLES.jobFinished,
		status: 409,
		detail: "Only a queued or running job can be cancelled.",
		jobStatus,
	};
}

/** The job as the REST API and the events represent it, without its points. */
export function toJob(record: JobRecord): Job {
	return {
		id: record.id,
		status: record.status,
		from: record.from,
		to: record.to,
		...(record.origin === null ? {} : { origin: record.origin }),
		total: record.total,
		processed: record.processed,
		createdAt: record.createdAt.toISOString(),
		updatedAt: record.updatedAt.toISOString(),
		...(record.startedAt === null
			? {}
			: { startedAt: record.startedAt.toISOString() }),
		...(record.finishedAt === null
			? {}
			: { finishedAt: record.finishedAt.toISOString() }),
		...(record.error === null ? {} : { error: record.error }),
	};
}

/** Ids, timestamps and problems over the repository; the runner does the converting. */
export class JobService implements IJobService {
	private readonly jobRepository: IJobRepository;
	private readonly jobRunner: IJobRunner;
	private readonly eventBus: IEventBus;

	public constructor({
		jobRepository,
		jobRunner,
		eventBus,
	}: Pick<Cradle, "jobRepository" | "jobRunner" | "eventBus">) {
		this.jobRepository = jobRepository;
		this.jobRunner = jobRunner;
		this.eventBus = eventBus;
	}

	public async submit(request: BatchConversionRequest): Promise<Job> {
		const now: Date = new Date();
		const record: JobRecord = {
			id: Bun.randomUUIDv7(),
			status: "queued",
			from: request.from,
			to: request.to,
			origin: request.origin ?? null,
			total: request.points.length,
			processed: 0,
			error: null,
			createdAt: now,
			updatedAt: now,
			startedAt: null,
			finishedAt: null,
		};
		await this.jobRepository.insert(record, request.points);
		this.jobRunner.enqueue(record.id);
		return toJob(record);
	}

	public async get(id: string): Promise<Job> {
		return toJob(await this.find(id));
	}

	public async result(id: string): Promise<JobResult> {
		const points: ConvertedPoint[] | undefined =
			await this.jobRepository.findResult(id);
		if (points !== undefined) {
			return { points };
		}
		throw new ProblemError(notCompleted((await this.find(id)).status));
	}

	public async cancel(id: string): Promise<Job> {
		const cancelled: JobRecord | undefined = await this.jobRepository.cancel(
			id,
			new Date(),
		);
		if (cancelled !== undefined) {
			const job: Job = toJob(cancelled);
			// With the abort in one step: the runner then publishes no progress after the cancellation.
			this.eventBus.publish("job.cancelled", job);
			this.jobRunner.abort(id);
			return job;
		}
		// Neither queued nor running: a status a job never leaves.
		const record: JobRecord = await this.find(id);
		if (record.status === "cancelled") {
			return toJob(record);
		}
		throw new ProblemError(finished(record.status));
	}

	private async find(id: string): Promise<JobRecord> {
		const record: JobRecord | undefined = await this.jobRepository.findById(id);
		if (record === undefined) {
			throw new ProblemError(NOT_FOUND);
		}
		return record;
	}
}
