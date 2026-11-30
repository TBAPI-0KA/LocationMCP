import type {
	ConvertedPoint,
	Frame,
	JobStatus,
	LlhPoint,
} from "@location-mcp/contracts";
import type {
	DataSource,
	EntityManager,
	Repository,
	UpdateResult,
} from "typeorm";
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
	/** Stores the progress of a running job and answers the job; undefined when it does not run. */
	progress(
		id: string,
		processed: number,
		now: Date,
	): Promise<JobRecord | undefined>;
	/**
	 * Completes a running job with its result, every point processed, and answers the job;
	 * undefined when it does not run.
	 */
	complete(
		id: string,
		result: ConvertedPoint[],
		now: Date,
	): Promise<JobRecord | undefined>;
	/**
	 * Makes a queued or running job failed with the error and answers it; undefined when it is
	 * neither. A queued job fails when it could not be started.
	 */
	fail(id: string, error: string, now: Date): Promise<JobRecord | undefined>;
	/** Makes every running job failed with the error and answers them, in id order. */
	failRunning(error: string, now: Date): Promise<JobRecord[]>;
	/** Cancels a queued or running job and answers it; undefined when no such job has the id. */
	cancel(id: string, now: Date): Promise<JobRecord | undefined>;
}

export class JobRepository implements IJobRepository {
	private readonly dataSource: DataSource;
	private readonly jobs: Repository<JobRow>;

	public constructor({ dataSource }: Pick<Cradle, "dataSource">) {
		this.dataSource = dataSource;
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
		return await this.findIds("queued");
	}

	public async start(id: string, now: Date): Promise<JobInput | undefined> {
		const started: JobRecord | undefined = await this.change(id, ["queued"], {
			status: "running",
			startedAt: now,
			updatedAt: now,
		});
		if (started === undefined) {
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
	): Promise<JobRecord | undefined> {
		return await this.change(id, ["running"], { processed, updatedAt: now });
	}

	public async complete(
		id: string,
		result: ConvertedPoint[],
		now: Date,
	): Promise<JobRecord | undefined> {
		return await this.change(id, ["running"], {
			status: "completed",
			result,
			processed: result.length,
			finishedAt: now,
			updatedAt: now,
		});
	}

	public async fail(
		id: string,
		error: string,
		now: Date,
	): Promise<JobRecord | undefined> {
		return await this.change(id, ["queued", "running"], {
			status: "failed",
			error,
			finishedAt: now,
			updatedAt: now,
		});
	}

	public async failRunning(error: string, now: Date): Promise<JobRecord[]> {
		const failed: JobRecord[] = [];
		for (const id of await this.findIds("running")) {
			const job: JobRecord | undefined = await this.fail(id, error, now);
			if (job !== undefined) {
				failed.push(job);
			}
		}
		return failed;
	}

	public async cancel(id: string, now: Date): Promise<JobRecord | undefined> {
		return await this.change(id, ["queued", "running"], {
			status: "cancelled",
			finishedAt: now,
			updatedAt: now,
		});
	}

	/** The ids of the jobs in the status, in id order. */
	private async findIds(status: JobStatus): Promise<string[]> {
		const rows: JobRow[] = await this.jobs.find({
			select: { id: true },
			where: { status },
			order: { id: "ASC" },
		});
		return rows.map((row: JobRow): string => row.id);
	}

	/**
	 * Applies the change when the job is in one of the statuses and answers the job as changed;
	 * undefined when it is in none.
	 */
	private async change(
		id: string,
		statuses: JobStatus[],
		change: Partial<JobRow>,
	): Promise<JobRecord | undefined> {
		return await this.dataSource.transaction(
			async (manager: EntityManager): Promise<JobRecord | undefined> => {
				const jobs: Repository<JobRow> = manager.getRepository(jobEntity);
				const result: UpdateResult = await jobs.update(
					{ id, status: In(statuses) },
					change,
				);
				// The update holds the row until the commit, so the job read back is the one it changed.
				return result.affected === 1
					? await jobs.findOneByOrFail({ id })
					: undefined;
			},
		);
	}
}
