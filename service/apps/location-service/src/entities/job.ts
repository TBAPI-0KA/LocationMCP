import type {
	ConvertedPoint,
	EcefPoint,
	EnuPoint,
	Frame,
	JobStatus,
	LlhPoint,
} from "@location-mcp/contracts";
import { EntitySchema } from "typeorm";

/** A point of a batch, in the frame the batch converts from. */
export type JobPoint = LlhPoint | EcefPoint | EnuPoint;

/** A row of `jobs` without its points: what a status read loads. */
export interface JobRecord {
	id: string;
	status: JobStatus;
	from: Frame;
	to: Frame;
	origin: LlhPoint | null;
	total: number;
	processed: number;
	error: string | null;
	createdAt: Date;
	updatedAt: Date;
	startedAt: Date | null;
	finishedAt: Date | null;
}

/** A whole row of `jobs`: the record with the input points and, once completed, the result. */
export interface JobRow extends JobRecord {
	points: JobPoint[];
	result: ConvertedPoint[] | null;
}

/**
 * Maps JobRow onto `jobs`; the migrations create the table and its index. The points and the
 * result are left out of every query that does not select them.
 */
export const jobEntity: EntitySchema<JobRow> =
	// TypeORM declares the plain options object of an entity schema as a class.
	// eslint-disable-next-line @typescript-eslint/no-unsafe-class-instance-assignment
	new EntitySchema<JobRow>({
		name: "Job",
		tableName: "jobs",
		columns: {
			id: { type: "uuid", primary: true },
			status: { type: "text" },
			from: { name: "from_frame", type: "text" },
			to: { name: "to_frame", type: "text" },
			origin: { type: "jsonb", nullable: true },
			points: { type: "jsonb", select: false },
			result: { type: "jsonb", nullable: true, select: false },
			total: { type: "integer" },
			processed: { type: "integer" },
			error: { type: "text", nullable: true },
			createdAt: { name: "created_at", type: "timestamptz" },
			updatedAt: { name: "updated_at", type: "timestamptz" },
			startedAt: { name: "started_at", type: "timestamptz", nullable: true },
			finishedAt: { name: "finished_at", type: "timestamptz", nullable: true },
		},
	});
