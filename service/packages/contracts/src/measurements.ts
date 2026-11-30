import { z } from "@hono/zod-openapi";
import {
	COORDINATE_LIMIT,
	type LlhPoint,
	llhPointSchema,
} from "./coordinates.ts";

export const DISTANCE_METHODS: readonly ["geodesic", "haversine", "chord"] = [
	"geodesic",
	"haversine",
	"chord",
];
export type DistanceMethod = (typeof DISTANCE_METHODS)[number];

export interface DistanceRequest {
	from: LlhPoint;
	to: LlhPoint;
	method: DistanceMethod;
}

export interface DistanceResult {
	distance: number;
	method: DistanceMethod;
	initialAzimuth?: number | undefined;
	finalAzimuth?: number | undefined;
}

export interface DestinationRequest {
	origin: LlhPoint;
	azimuth: number;
	distance: number;
}

export interface DestinationResult {
	point: LlhPoint;
	finalAzimuth: number;
}

export interface AreaRequest {
	vertices: LlhPoint[];
}

export interface AreaResult {
	area: number;
	perimeter: number;
}

const azimuthSchema: z.ZodType<number> = z.number().min(0).lt(360).openapi({
	description: "Degrees clockwise from true north, in [0, 360).",
	example: 45,
});

export const distanceRequestSchema: z.ZodType<DistanceRequest> = z
	.strictObject({
		from: llhPointSchema,
		to: llhPointSchema,
		method: z.enum(DISTANCE_METHODS).default("geodesic"),
	})
	.openapi("DistanceRequest");

export const distanceResultSchema: z.ZodType<DistanceResult> = z
	.object({
		distance: z.number().min(0).openapi({ description: "Meters." }),
		method: z.enum(DISTANCE_METHODS),
		initialAzimuth: azimuthSchema.optional(),
		finalAzimuth: azimuthSchema.optional(),
	})
	.openapi("DistanceResult");

export const destinationRequestSchema: z.ZodType<DestinationRequest> = z
	.strictObject({
		origin: llhPointSchema,
		azimuth: azimuthSchema,
		distance: z
			.number()
			.min(0)
			.max(COORDINATE_LIMIT)
			.openapi({ description: "Meters, in [0, 1e9]." }),
	})
	.openapi("DestinationRequest");

export const destinationResultSchema: z.ZodType<DestinationResult> = z
	.object({ point: llhPointSchema, finalAzimuth: azimuthSchema })
	.openapi("DestinationResult");

export const areaRequestSchema: z.ZodType<AreaRequest> = z
	.strictObject({ vertices: z.array(llhPointSchema).min(3) })
	.openapi("AreaRequest");

export const areaResultSchema: z.ZodType<AreaResult> = z
	.object({
		area: z.number().min(0).openapi({ description: "Square meters." }),
		perimeter: z.number().min(0).openapi({ description: "Meters." }),
	})
	.openapi("AreaResult");
