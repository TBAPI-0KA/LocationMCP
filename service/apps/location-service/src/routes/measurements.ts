import type { RouteHandler } from "@hono/zod-openapi";
import type {
	AreaRequest,
	DestinationRequest,
	DistanceRequest,
} from "@location-mcp/contracts";
import {
	areaRequestSchema,
	areaResultSchema,
	destinationRequestSchema,
	destinationResultSchema,
	distanceRequestSchema,
	distanceResultSchema,
} from "@location-mcp/contracts";
import type { App } from "../app.ts";
import type { Cradle } from "../container.ts";
import type { JsonPostRoute } from "./json-post.ts";
import { jsonPostRoute } from "./json-post.ts";

type Context<Body> = Parameters<RouteHandler<JsonPostRoute<Body>>>[0];

const distanceRoute: JsonPostRoute<DistanceRequest> = jsonPostRoute({
	path: "/api/v1/geodesy/distance",
	tag: "Geodesy",
	summary: "Distance and azimuths between two points",
	requestSchema: distanceRequestSchema,
	resultSchema: distanceResultSchema,
	resultDescription:
		"The distance in meters, with the azimuths the method defines.",
});

const destinationRoute: JsonPostRoute<DestinationRequest> = jsonPostRoute({
	path: "/api/v1/geodesy/destination",
	tag: "Geodesy",
	summary: "Destination of a geodesic",
	requestSchema: destinationRequestSchema,
	resultSchema: destinationResultSchema,
	resultDescription: "The point reached and the azimuth there.",
});

const areaRoute: JsonPostRoute<AreaRequest> = jsonPostRoute({
	path: "/api/v1/geodesy/area",
	tag: "Geodesy",
	summary: "Area and perimeter of a geodesic polygon",
	requestSchema: areaRequestSchema,
	resultSchema: areaResultSchema,
	resultDescription: "The area in square meters and the perimeter in meters.",
});

export function registerMeasurementRoutes(
	app: App,
	{ measurementService }: Pick<Cradle, "measurementService">,
): void {
	app.openapi(
		distanceRoute,
		(c: Context<DistanceRequest>): Response =>
			c.json(measurementService.distance(c.req.valid("json")), 200),
	);
	app.openapi(
		destinationRoute,
		(c: Context<DestinationRequest>): Response =>
			c.json(measurementService.destination(c.req.valid("json")), 200),
	);
	app.openapi(
		areaRoute,
		(c: Context<AreaRequest>): Response =>
			c.json(measurementService.area(c.req.valid("json")), 200),
	);
}
