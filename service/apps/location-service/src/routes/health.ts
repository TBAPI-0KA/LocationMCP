import type { RouteConfig, RouteHandler } from "@hono/zod-openapi";
import { createRoute, z } from "@hono/zod-openapi";
import { HTTPException } from "hono/http-exception";
import type { App } from "../app.ts";
import type { Cradle } from "../container.ts";
import type { ProblemDetails } from "../problem.ts";
import { PROBLEM_CONTENT_TYPE } from "../problem.ts";

interface Health {
	status: "ok";
	version: string;
	builtAt?: string | undefined;
}

interface Ready {
	status: "ready";
}

type Context<R extends RouteConfig> = Parameters<RouteHandler<R>>[0];

const healthSchema: z.ZodType<Health> = z.object({
	status: z.literal("ok"),
	version: z.string(),
	builtAt: z.string().optional(),
});

const readySchema: z.ZodType<Ready> = z.object({ status: z.literal("ready") });

const problemSchema: z.ZodType<ProblemDetails> = z.object({
	type: z.string(),
	title: z.string(),
	status: z.number().int(),
	detail: z.string().optional(),
});

const liveRoute: ReturnType<typeof createRoute> = createRoute({
	method: "get",
	path: "/health",
	responses: {
		200: {
			description: "The process is running.",
			content: { "application/json": { schema: healthSchema } },
		},
	},
});

const readyRoute: ReturnType<typeof createRoute> = createRoute({
	method: "get",
	path: "/health/ready",
	responses: {
		200: {
			description: "The database answers.",
			content: { "application/json": { schema: readySchema } },
		},
		503: {
			description: "The database does not answer.",
			content: { [PROBLEM_CONTENT_TYPE]: { schema: problemSchema } },
		},
	},
});

export function registerHealthRoutes(
	app: App,
	{
		version,
		databaseProbe,
		logger,
	}: Pick<Cradle, "version" | "databaseProbe" | "logger">,
): void {
	app.openapi(liveRoute, (c: Context<typeof liveRoute>) =>
		c.json(
			{
				status: "ok",
				version: version.commit,
				...(version.builtAt === undefined ? {} : { builtAt: version.builtAt }),
			},
			200,
		),
	);
	app.openapi(readyRoute, async (c: Context<typeof readyRoute>) => {
		try {
			await databaseProbe.check();
		} catch (error: unknown) {
			logger.warn({ err: error }, "Readiness check failed");
			throw new HTTPException(503, {
				message: "The database is not available.",
			});
		}
		return c.json({ status: "ready" }, 200);
	});
}
