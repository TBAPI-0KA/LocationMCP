import { z } from "@hono/zod-openapi";
import { type JobStatus, jobStatusSchema } from "./jobs.ts";

export const PROBLEM_CONTENT_TYPE: string = "application/problem+json";

export const PROBLEM_TYPES: {
	readonly validationError: "/api/v1/problems/validation-error";
	readonly placeNameTaken: "/api/v1/problems/place-name-taken";
	readonly jobNotCompleted: "/api/v1/problems/job-not-completed";
	readonly jobFinished: "/api/v1/problems/job-finished";
} = {
	validationError: "/api/v1/problems/validation-error",
	placeNameTaken: "/api/v1/problems/place-name-taken",
	jobNotCompleted: "/api/v1/problems/job-not-completed",
	jobFinished: "/api/v1/problems/job-finished",
};

export const PROBLEM_TITLES: {
	readonly validationError: "Validation Error";
	readonly placeNameTaken: "Place Name Taken";
	readonly jobNotCompleted: "Job Not Completed";
	readonly jobFinished: "Job Finished";
} = {
	validationError: "Validation Error",
	placeNameTaken: "Place Name Taken",
	jobNotCompleted: "Job Not Completed",
	jobFinished: "Job Finished",
};

/** RFC 9457 problem details. Plain HTTP errors use the `about:blank` type. */
export interface ProblemDetails {
	type: string;
	title: string;
	status: number;
	detail?: string | undefined;
}

/** One invalid field: `pointer` into the body, or `parameter` of the path or query. */
export interface ValidationErrorItem {
	detail: string;
	pointer?: string | undefined;
	parameter?: string | undefined;
}

export interface ValidationProblem extends ProblemDetails {
	type: typeof PROBLEM_TYPES.validationError;
	status: 400;
	errors: ValidationErrorItem[];
}

export interface PlaceNameTakenProblem extends ProblemDetails {
	type: typeof PROBLEM_TYPES.placeNameTaken;
	status: 409;
}

export interface JobNotCompletedProblem extends ProblemDetails {
	type: typeof PROBLEM_TYPES.jobNotCompleted;
	status: 409;
	jobStatus: JobStatus;
}

export interface JobFinishedProblem extends ProblemDetails {
	type: typeof PROBLEM_TYPES.jobFinished;
	status: 409;
	jobStatus: JobStatus;
}

export const problemDetailsSchema: z.ZodType<ProblemDetails> = z
	.object({
		type: z.string().openapi({ example: "about:blank" }),
		title: z.string().openapi({ example: "Not Found" }),
		status: z.number().int().min(100).max(599).openapi({ example: 404 }),
		detail: z.string().optional(),
	})
	.openapi("ProblemDetails");

export const validationErrorItemSchema: z.ZodType<ValidationErrorItem> = z
	.object({
		detail: z.string(),
		pointer: z.string().optional().openapi({ example: "#/point/latitude" }),
		parameter: z.string().optional().openapi({ example: "limit" }),
	})
	.refine(
		(item: ValidationErrorItem): boolean =>
			(item.pointer === undefined) !== (item.parameter === undefined),
		{ error: "exactly one of pointer and parameter is required" },
	)
	.openapi("ValidationErrorItem");

export const validationProblemSchema: z.ZodType<ValidationProblem> = z
	.object({
		type: z.literal(PROBLEM_TYPES.validationError),
		title: z.string(),
		status: z.literal(400),
		detail: z.string().optional(),
		errors: z.array(validationErrorItemSchema),
	})
	.openapi("ValidationProblem");

export const placeNameTakenProblemSchema: z.ZodType<PlaceNameTakenProblem> = z
	.object({
		type: z.literal(PROBLEM_TYPES.placeNameTaken),
		title: z.string(),
		status: z.literal(409),
		detail: z.string().optional(),
	})
	.openapi("PlaceNameTakenProblem");

export const jobNotCompletedProblemSchema: z.ZodType<JobNotCompletedProblem> = z
	.object({
		type: z.literal(PROBLEM_TYPES.jobNotCompleted),
		title: z.string(),
		status: z.literal(409),
		detail: z.string().optional(),
		jobStatus: jobStatusSchema,
	})
	.openapi("JobNotCompletedProblem");

export const jobFinishedProblemSchema: z.ZodType<JobFinishedProblem> = z
	.object({
		type: z.literal(PROBLEM_TYPES.jobFinished),
		title: z.string(),
		status: z.literal(409),
		detail: z.string().optional(),
		jobStatus: jobStatusSchema,
	})
	.openapi("JobFinishedProblem");
