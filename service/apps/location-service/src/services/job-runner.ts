import { setTimeout as delay } from "node:timers/promises";
import type {
	ConversionRequest,
	ConvertedPoint,
} from "@location-mcp/contracts";
import type { Logger } from "pino";
import type { Cradle } from "../container.ts";
import type {
	IJobRepository,
	JobInput,
} from "../repositories/job-repository.ts";
import type { IConversionService } from "./conversion-service.ts";

/** The error of a job that was running when the service stopped. */
export const INTERRUPTED_ERROR: string = "interrupted";

/** The error of a job that failed unexpectedly; the cause goes to the log only. */
export const FAILED_ERROR: string = "The job failed.";

/** Runs the stored jobs in the background, at most the configured number at once. */
export interface IJobRunner {
	/** At startup: fails the jobs left running as interrupted and queues the queued ones in id order. */
	recover(): Promise<void>;
	/** Queues a stored job; it starts once a slot is free. */
	enqueue(id: string): void;
	/** Interrupts the job if it runs; the caller has stored it cancelled already. */
	abort(id: string): void;
	/**
	 * Refuses new work, aborts the running jobs and resolves once they have settled. Their rows
	 * stay running, so the next startup fails them as interrupted.
	 */
	stop(): Promise<void>;
}

interface ActiveJob {
	controller: AbortController;
	settled: Promise<void>;
}

/**
 * A FIFO of job ids and `concurrency` slots. Every write applies only to a running job, so a job
 * cancelled meanwhile is dropped without a write, and an abort ends its delay at once.
 */
export class JobRunner implements IJobRunner {
	private readonly jobRepository: IJobRepository;
	private readonly conversionService: IConversionService;
	private readonly logger: Logger;
	private readonly concurrency: number;
	private readonly pointDelayMs: number;
	private readonly progressIntervalMs: number;
	private readonly queue: string[] = [];
	private readonly active: Map<string, ActiveJob> = new Map<
		string,
		ActiveJob
	>();
	private stopped: boolean = false;

	public constructor({
		jobRepository,
		conversionService,
		logger,
		config: { jobs },
	}: Pick<
		Cradle,
		"jobRepository" | "conversionService" | "logger" | "config"
	>) {
		this.jobRepository = jobRepository;
		this.conversionService = conversionService;
		this.logger = logger;
		this.concurrency = jobs.concurrency;
		this.pointDelayMs = jobs.point_delay_ms;
		this.progressIntervalMs = jobs.progress_interval_ms;
	}

	public async recover(): Promise<void> {
		await this.jobRepository.failRunning(INTERRUPTED_ERROR, new Date());
		for (const id of await this.jobRepository.findQueuedIds()) {
			this.enqueue(id);
		}
	}

	public enqueue(id: string): void {
		if (this.stopped) {
			return;
		}
		this.queue.push(id);
		this.startNext();
	}

	public abort(id: string): void {
		this.active.get(id)?.controller.abort();
	}

	public async stop(): Promise<void> {
		this.stopped = true;
		this.queue.length = 0;
		const active: ActiveJob[] = [...this.active.values()];
		for (const job of active) {
			job.controller.abort();
		}
		await Promise.all(
			active.map((job: ActiveJob): Promise<void> => job.settled),
		);
	}

	/** Starts queued jobs while a slot is free. */
	private startNext(): void {
		while (!this.stopped && this.active.size < this.concurrency) {
			const id: string | undefined = this.queue.shift();
			if (id === undefined) {
				return;
			}
			const controller: AbortController = new AbortController();
			const settled: Promise<void> = this.run(id, controller.signal)
				.catch((error: unknown): void => {
					// Not even the failure could be stored; the row stays as it was.
					this.logger.error(
						{ err: error, jobId: id },
						"Job failure not stored",
					);
				})
				.finally((): void => {
					this.active.delete(id);
					this.startNext();
				});
			this.active.set(id, { controller, settled });
		}
	}

	/** Runs the job to its end; returns without a write once it is cancelled or the runner stops. */
	private async run(id: string, signal: AbortSignal): Promise<void> {
		try {
			// A job cancelled while it was queued is no longer queued, and is skipped.
			const input: JobInput | undefined = await this.jobRepository.start(
				id,
				new Date(),
			);
			if (input === undefined || signal.aborted) {
				return;
			}
			const result: ConvertedPoint[] | undefined = await this.convert(
				id,
				input,
				signal,
			);
			if (result !== undefined) {
				await this.jobRepository.complete(id, result, new Date());
			}
		} catch (error: unknown) {
			if (signal.aborted) {
				return;
			}
			this.logger.error({ err: error, jobId: id }, "Job failed");
			await this.jobRepository.fail(id, FAILED_ERROR, new Date());
		}
	}

	/**
	 * The converted points, writing the progress whenever the interval has passed since the last
	 * write; undefined when the job no longer runs. Rejects once the job is aborted.
	 */
	private async convert(
		id: string,
		{ from, to, origin, points }: JobInput,
		signal: AbortSignal,
	): Promise<ConvertedPoint[] | undefined> {
		const result: ConvertedPoint[] = [];
		let lastWrite: number = Date.now();
		for (const point of points) {
			// A zero delay skips the timer, which costs about a millisecond even when empty.
			if (this.pointDelayMs > 0) {
				await delay(this.pointDelayMs, undefined, { signal });
			}
			signal.throwIfAborted();
			// The points were validated against `from` when the job was submitted.
			result.push(
				this.conversionService.convert({
					from,
					to,
					origin,
					point,
				} as ConversionRequest),
			);
			if (
				result.length < points.length &&
				Date.now() - lastWrite >= this.progressIntervalMs
			) {
				if (
					!(await this.jobRepository.progress(id, result.length, new Date()))
				) {
					return undefined;
				}
				lastWrite = Date.now();
			}
		}
		return result;
	}
}
