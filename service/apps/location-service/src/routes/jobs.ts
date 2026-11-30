import type { RouteConfig, RouteHandler } from "@hono/zod-openapi";
import { createRoute } from "@hono/zod-openapi";
import {
	jobFinishedProblemSchema,
	jobIdParamsSchema,
	jobNotCompletedProblemSchema,
	jobResultSchema,
	jobSchema,
	problemDetailsSchema,
} from "@location-mcp/contracts";
import type { App } from "../app.ts";
import type { Cradle } from "../container.ts";
import type { ApiRoute, ResponseConfig } from "./openapi.ts";
import {
	INVALID_PARAMETERS_RESPONSE,
	jsonResponseConfig,
	problemResponseConfig,
	UNEXPECTED_ERROR_RESPONSE,
} from "./openapi.ts";

interface IdRequest {
	params: typeof jobIdParamsSchema;
}

type ReadRoute = ApiRoute<"get", IdRequest>;
type CancelRoute = ApiRoute<"delete", IdRequest>;

type Context<R extends RouteConfig> = Parameters<RouteHandler<R>>[0];

/** The jobs a batch conversion creates; the batch route answers with a Location below it. */
export const JOBS_PATH: string = "/api/v1/jobs";
const JOB_PATH: string = `${JOBS_PATH}/{id}`;
const TAGS: string[] = ["Jobs"];

const NOT_FOUND_RESPONSE: ResponseConfig = problemResponseConfig(
	"No job has this id.",
	problemDetailsSchema,
);

const readJobRoute: ReadRoute = createRoute({
	method: "get",
	path: JOB_PATH,
	tags: TAGS,
	summary: "Read a job",
	description:
		"The job's status and progress; the converted points are fetched separately once it completes.",
	request: { params: jobIdParamsSchema },
	responses: {
		200: jsonResponseConfig("The job.", jobSchema),
		400: INVALID_PARAMETERS_RESPONSE,
		404: NOT_FOUND_RESPONSE,
		500: UNEXPECTED_ERROR_RESPONSE,
	},
});

const jobResultRoute: ReadRoute = createRoute({
	method: "get",
	path: `${JOB_PATH}/result`,
	tags: TAGS,
	summary: "Read the result of a completed job",
	request: { params: jobIdParamsSchema },
	responses: {
		200: jsonResponseConfig(
			"The converted points, in input order.",
			jobResultSchema,
		),
		400: INVALID_PARAMETERS_RESPONSE,
		404: NOT_FOUND_RESPONSE,
		409: problemResponseConfig(
			"The job has not completed; `jobStatus` tells whether it still may.",
			jobNotCompletedProblemSchema,
		),
		500: UNEXPECTED_ERROR_RESPONSE,
	},
});

const cancelJobRoute: CancelRoute = createRoute({
	method: "delete",
	path: JOB_PATH,
	tags: TAGS,
	summary: "Cancel a job",
	description:
		"Cancels a queued or running job; a job cancelled before is answered as it is.",
	request: { params: jobIdParamsSchema },
	responses: {
		200: jsonResponseConfig("The job, cancelled.", jobSchema),
		400: INVALID_PARAMETERS_RESPONSE,
		404: NOT_FOUND_RESPONSE,
		409: problemResponseConfig(
			"The job has completed or failed.",
			jobFinishedProblemSchema,
		),
		500: UNEXPECTED_ERROR_RESPONSE,
	},
});

export function registerJobRoutes(
	app: App,
	{ jobService }: Pick<Cradle, "jobService">,
): void {
	app.openapi(
		readJobRoute,
		async (c: Context<ReadRoute>): Promise<Response> =>
			c.json(await jobService.get(c.req.valid("param").id), 200),
	);
	app.openapi(
		jobResultRoute,
		async (c: Context<ReadRoute>): Promise<Response> =>
			c.json(await jobService.result(c.req.valid("param").id), 200),
	);
	app.openapi(
		cancelJobRoute,
		async (c: Context<CancelRoute>): Promise<Response> =>
			c.json(await jobService.cancel(c.req.valid("param").id), 200),
	);
}
