import type {
	ConvertedPoint,
	Frame,
	JobStatus,
	LlhPoint,
} from "@location-mcp/contracts";
import type { Repository, UpdateResult } from "typeorm";
import { In } from "typeorm";
import type { Cradle } from "../container.ts";
import type { JobPoint, JobRecord, JobRow } from "../entities/job.ts";
import { jobEntity } from "../entities/job.ts";

/** What the runner converts: the frames, the origin and the input points of a job. */
export interface JobInput {
	from: Frame;
	to: Frame;
	origin: LlhPoint | undefined;
	points: JobPoint[];
}

/**
 * Jobs and their points. Every change of status applies only from the statuses it leaves, so the
 * database settles a race: of a completion and a cancellation, exactly one finds its row.
 */
export interface IJobRepository {
	/** Stores a new job with its input points. */
	insert(job: JobRecord, points: JobPoint[]): Promise<void>;
	/** The job without its points; undefined when no job has the id. */
	findById(id: string): Promise<JobRecord | undefined>;
	/** The converted points; undefined unless a completed job has the id. */
	findResult(id: string): Promise<ConvertedPoint[] | undefined>;
	/** The ids of the queued jobs, in id order. */
	findQueuedIds(): Promise<string[]>;
	/** Makes a queued job running and answers its input; undefined when it is not queued. */
	start(id: string, now: Date): Promise<JobInput | undefined>;
	/** Stores the progress of a running job; false when it does not run. */
	progress(id: string, processed: number, now: Date): Promise<boolean>;
	/** Completes a running job with its result, every point processed; false when it does not run. */
	complete(id: string, result: ConvertedPoint[], now: Date): Promise<boolean>;
	/** Makes a running job failed with the error; false when it does not run. */
	fail(id: string, error: string, now: Date): Promise<boolean>;
	/** Makes every running job failed with the error. */
	failRunning(error: string, now: Date): Promise<void>;
	/** Cancels a queued or running job and answers it; undefined when no such job has the id. */
	cancel(id: string, now: Date): Promise<JobRecord | undefined>;
}

export class JobRepository implements IJobRepository {
	private readonly jobs: Repository<JobRow>;

	public constructor({ dataSource }: Pick<Cradle, "dataSource">) {
		this.jobs = dataSource.getRepository(jobEntity);
	}

	public async insert(job: JobRecord, points: JobPoint[]): Promise<void> {
		await this.jobs.insert({ ...job, points, result: null });
	}

	public async findById(id: string): Promise<JobRecord | undefined> {
		return (await this.jobs.findOneBy({ id })) ?? undefined;
	}

	public async findResult(id: string): Promise<ConvertedPoint[] | undefined> {
		const row: JobRow | null = await this.jobs.findOne({
			select: { id: true, result: true },
			where: { id, status: "completed" },
		});
		return row?.result ?? undefined;
	}

	public async findQueuedIds(): Promise<string[]> {
		const rows: JobRow[] = await this.jobs.find({
			select: { id: true },
			where: { status: "queued" },
			order: { id: "ASC" },
		});
		return rows.map((row: JobRow): string => row.id);
	}

	public async start(id: string, now: Date): Promise<JobInput | undefined> {
		if (
			!(await this.change(id, ["queued"], {
				status: "running",
				startedAt: now,
				updatedAt: now,
			}))
		) {
			return undefined;
		}
		// The input never changes, so reading it after the update needs no lock.
		const row: JobRow = await this.jobs.findOneOrFail({
			select: { id: true, from: true, to: true, origin: true, points: true },
			where: { id },
		});
		return {
			from: row.from,
			to: row.to,
			origin: row.origin ?? undefined,
			points: row.points,
		};
	}

	public async progress(
		id: string,
		processed: number,
		now: Date,
	): Promise<boolean> {
		return await this.change(id, ["running"], { processed, updatedAt: now });
	}

	public async complete(
		id: string,
		result: ConvertedPoint[],
		now: Date,
	): Promise<boolean> {
		return await this.change(id, ["running"], {
			status: "completed",
			result,
			processed: result.length,
			finishedAt: now,
			updatedAt: now,
		});
	}

	public async fail(id: string, error: string, now: Date): Promise<boolean> {
		return await this.change(id, ["running"], {
			status: "failed",
			error,
			finishedAt: now,
			updatedAt: now,
		});
	}

	public async failRunning(error: string, now: Date): Promise<void> {
		await this.jobs.update(
			{ status: "running" },
			{ status: "failed", error, finishedAt: now, updatedAt: now },
		);
	}

	public async cancel(id: string, now: Date): Promise<JobRecord | undefined> {
		const cancelled: boolean = await this.change(id, ["queued", "running"], {
			status: "cancelled",
			finishedAt: now,
			updatedAt: now,
		});
		// A cancelled job changes no more, so the row read back is the one cancelled.
		return cancelled ? await this.findById(id) : undefined;
	}

	/** Applies the change when the job is in one of the statuses; false when it is in none. */
	private async change(
		id: string,
		statuses: JobStatus[],
		change: Partial<JobRow>,
	): Promise<boolean> {
		const result: UpdateResult = await this.jobs.update(
			{ id, status: In(statuses) },
			change,
		);
		return result.affected === 1;
	}
}
