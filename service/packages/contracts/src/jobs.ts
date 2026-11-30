import { z } from "@hono/zod-openapi";
import { idSchema, timestampSchema } from "./common.ts";
import { type ConvertedPoint, convertedPointSchema } from "./conversions.ts";
import {
	type Frame,
	frameSchema,
	type LlhPoint,
	llhPointSchema,
} from "./coordinates.ts";

export const JOB_STATUSES: readonly [
	"queued",
	"running",
	"completed",
	"failed",
	"cancelled",
] = ["queued", "running", "completed", "failed", "cancelled"];
export type JobStatus = (typeof JOB_STATUSES)[number];

/** A job carries neither its input nor its result points, so a status read stays small. */
export interface Job {
	id: string;
	status: JobStatus;
	from: Frame;
	to: Frame;
	origin?: LlhPoint | undefined;
	total: number;
	processed: number;
	createdAt: string;
	updatedAt: string;
	startedAt?: string | undefined;
	finishedAt?: string | undefined;
	error?: string | undefined;
}

export interface JobResult {
	points: ConvertedPoint[];
}

export interface JobIdParams {
	id: string;
}

export const jobStatusSchema: z.ZodType<JobStatus> = z
	.enum(JOB_STATUSES)
	.openapi("JobStatus", { example: "running" });

export const jobSchema: z.ZodType<Job> = z
	.object({
		id: idSchema,
		status: jobStatusSchema,
		from: frameSchema,
		to: frameSchema,
		origin: llhPointSchema.optional(),
		total: z.number().int().min(0),
		processed: z.number().int().min(0),
		createdAt: timestampSchema,
		updatedAt: timestampSchema,
		startedAt: timestampSchema.optional(),
		finishedAt: timestampSchema.optional(),
		error: z.string().optional(),
	})
	.openapi("Job");

export const jobResultSchema: z.ZodType<JobResult> = z
	.object({ points: z.array(convertedPointSchema) })
	.openapi("JobResult");

// A route parameter schema keeps its Zod object type, as in places.ts.
export const jobIdParamsSchema: z.ZodObject<{ id: z.ZodType<string> }> =
	z.object({
		id: idSchema.openapi({ param: { name: "id", in: "path" } }),
	}) satisfies z.ZodType<JobIdParams>;
