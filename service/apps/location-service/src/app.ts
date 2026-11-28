import { OpenAPIHono } from "@hono/zod-openapi";
import type { Context, Env, Next } from "hono";
import { HTTPException } from "hono/http-exception";
import type { Cradle } from "./container.ts";
import { problemResponse, toProblem } from "./problem.ts";
import { registerHealthRoutes } from "./routes/health.ts";

export type App = OpenAPIHono;

export function createApp(
	cradle: Pick<Cradle, "logger" | "version" | "databaseProbe">,
): App {
	const app: App = new OpenAPIHono<Env>({
		defaultHook: (result: { success: boolean }): Response | undefined =>
			result.success
				? undefined
				: problemResponse(
						toProblem(400, "The request does not match the expected schema."),
					),
	});

	app.use(async (c: Context, next: Next): Promise<void> => {
		const start: number = performance.now();
		await next();
		cradle.logger.info(
			{
				method: c.req.method,
				path: c.req.path,
				status: c.res.status,
				durationMs: Math.round(performance.now() - start),
			},
			"request",
		);
	});

	app.notFound((): Response => problemResponse(toProblem(404)));
	app.onError((error: Error): Response => {
		if (error instanceof HTTPException) {
			return problemResponse(toProblem(error.status, error.message));
		}
		cradle.logger.error({ err: error }, "Unhandled error");
		return problemResponse(toProblem(500));
	});

	registerHealthRoutes(app, cradle);
	return app;
}
