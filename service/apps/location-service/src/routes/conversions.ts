import type { RouteHandler } from "@hono/zod-openapi";
import type { ConversionRequest } from "@location-mcp/contracts";
import {
	conversionRequestSchema,
	conversionResultSchema,
} from "@location-mcp/contracts";
import type { App } from "../app.ts";
import type { Cradle } from "../container.ts";
import type { JsonPostRoute } from "./json-post.ts";
import { jsonPostRoute } from "./json-post.ts";

type Route = JsonPostRoute<ConversionRequest>;

const conversionRoute: Route = jsonPostRoute({
	path: "/api/v1/conversions",
	tag: "Conversions",
	summary: "Convert a point between LLH, ECEF and ENU",
	requestSchema: conversionRequestSchema,
	resultSchema: conversionResultSchema,
	resultDescription: "The converted point, in the members of the target frame.",
});

export function registerConversionRoutes(
	app: App,
	{ conversionService }: Pick<Cradle, "conversionService">,
): void {
	app.openapi(
		conversionRoute,
		(c: Parameters<RouteHandler<Route>>[0]): Response =>
			c.json({ point: conversionService.convert(c.req.valid("json")) }, 200),
	);
}
