import { OpenAPIHono } from "@hono/zod-openapi";
import type { Context, Env, Next } from "hono";
import { bodyLimit } from "hono/body-limit";
import { HTTPException } from "hono/http-exception";
import type { z } from "zod";
import type { Cradle } from "./container.ts";
import {
	ProblemError,
	problemResponse,
	toProblem,
	toValidationProblem,
} from "./problem.ts";
import { registerConversionRoutes } from "./routes/conversions.ts";
import { registerDocsRoutes } from "./routes/docs.ts";
import { registerEventRoutes } from "./routes/events.ts";
import { registerHealthRoutes } from "./routes/health.ts";
import { registerJobRoutes } from "./routes/jobs.ts";
import { registerMeasurementRoutes } from "./routes/measurements.ts";
import { registerPlaceRoutes } from "./routes/places.ts";

export type App = OpenAPIHono;

export function createApp(
	cradle: Pick<
		Cradle,
		| "config"
		| "logger"
		| "version"
		| "databaseProbe"
		| "eventBus"
		| "conversionService"
		| "measurementService"
		| "placeService"
		| "jobService"
	>,
): App {
	const app: App = new OpenAPIHono<Env>({
		defaultHook: (
			result: { target: string } & (
				| { success: true }
				| { success: false; error: z.ZodError }
			),
		): Response | undefined =>
			result.success
				? undefined
				: problemResponse(toValidationProblem(result.error, result.target)),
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

	// Bun's own limit is lifted (see service.ts), so this is the one that answers.
	app.use(
		bodyLimit({
			maxSize: cradle.config.http.max_body_bytes,
			onError: (): Response => problemResponse(toProblem(413)),
		}),
	);

	app.notFound((): Response => problemResponse(toProblem(404)));
	app.onError((error: Error): Response => {
		if (error instanceof ProblemError) {
			return problemResponse(error.problem);
		}
		if (error instanceof HTTPException) {
			return problemResponse(toProblem(error.status, error.message));
		}
		cradle.logger.error({ err: error }, "Unhandled error");
		return problemResponse(toProblem(500));
	});

	registerHealthRoutes(app, cradle);
	registerConversionRoutes(app, cradle);
	registerMeasurementRoutes(app, cradle);
	registerPlaceRoutes(app, cradle);
	registerJobRoutes(app, cradle);
	registerEventRoutes(app, cradle);
	registerDocsRoutes(app, cradle);
	return app;
}
