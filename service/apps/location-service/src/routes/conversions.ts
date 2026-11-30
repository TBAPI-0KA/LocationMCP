import type { RouteHandler } from "@hono/zod-openapi";
import { createRoute, z } from "@hono/zod-openapi";
import type {
	BatchConversionRequest,
	ConversionRequest,
	Job,
} from "@location-mcp/contracts";
import {
	conversionRequestSchema,
	conversionResultSchema,
	createBatchConversionRequestSchema,
	jobSchema,
} from "@location-mcp/contracts";
import type { App } from "../app.ts";
import type { Cradle } from "../container.ts";
import { JOBS_PATH } from "./jobs.ts";
import type { JsonPostRoute } from "./json-post.ts";
import { jsonPostRoute } from "./json-post.ts";
import {
	INVALID_BODY_RESPONSE,
	jsonBody,
	TOO_LARGE_RESPONSE,
	UNEXPECTED_ERROR_RESPONSE,
} from "./openapi.ts";

type Route = JsonPostRoute<ConversionRequest>;
type BatchRoute = JsonPostRoute<BatchConversionRequest>;

const CONVERSIONS_PATH: string = "/api/v1/conversions";
const TAG: string = "Conversions";

const conversionRoute: Route = jsonPostRoute({
	path: CONVERSIONS_PATH,
	tag: TAG,
	summary: "Convert a point between LLH, ECEF and ENU",
	requestSchema: conversionRequestSchema,
	resultSchema: conversionResultSchema,
	resultDescription: "The converted point, in the members of the target frame.",
});

/** Built at registration: the schema states the configured maximum of points. */
function batchConversionRoute(maxPoints: number): BatchRoute {
	return createRoute({
		method: "post",
		path: `${CONVERSIONS_PATH}/batch`,
		tags: [TAG],
		summary: "Convert a batch of points as a job",
		description:
			"Queues the conversion of every point; follow the job at its Location and fetch its result once it completes.",
		request: {
			body: jsonBody(createBatchConversionRequestSchema(maxPoints)),
		},
		responses: {
			202: {
				description: "The job, queued.",
				headers: z.object({
					Location: z.string().openapi({
						description: "The path of the job.",
						example: "/api/v1/jobs/0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90",
					}),
				}),
				content: { "application/json": { schema: jobSchema } },
			},
			400: INVALID_BODY_RESPONSE,
			413: TOO_LARGE_RESPONSE,
			500: UNEXPECTED_ERROR_RESPONSE,
		},
	});
}

export function registerConversionRoutes(
	app: App,
	{
		conversionService,
		jobService,
		config,
	}: Pick<Cradle, "conversionService" | "jobService" | "config">,
): void {
	app.openapi(
		conversionRoute,
		(c: Parameters<RouteHandler<Route>>[0]): Response =>
			c.json({ point: conversionService.convert(c.req.valid("json")) }, 200),
	);
	app.openapi(
		batchConversionRoute(config.jobs.max_points),
		async (c: Parameters<RouteHandler<BatchRoute>>[0]): Promise<Response> => {
			const job: Job = await jobService.submit(c.req.valid("json"));
			return c.json(job, 202, { Location: `${JOBS_PATH}/${job.id}` });
		},
	);
}
