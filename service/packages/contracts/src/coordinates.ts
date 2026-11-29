import { z } from "@hono/zod-openapi";

/** Bound of heights, of ECEF and ENU components and of destination distances, in meters. */
export const COORDINATE_LIMIT: number = 1e9;

export const FRAMES: readonly ["llh", "ecef", "enu"] = ["llh", "ecef", "enu"];
export type Frame = (typeof FRAMES)[number];

export interface LlhPoint {
	latitude: number;
	longitude: number;
	height: number;
}

export interface EcefPoint {
	x: number;
	y: number;
	z: number;
}

export interface EnuPoint {
	east: number;
	north: number;
	up: number;
}

export const frameSchema: z.ZodType<Frame> = z
	.enum(FRAMES)
	.openapi("Frame", { example: "llh" });

export const latitudeSchema: z.ZodType<number> = z
	.number()
	.min(-90)
	.max(90)
	.openapi({ description: "Degrees, in [-90, 90].", example: 48.8584 });

export const longitudeSchema: z.ZodType<number> = z
	.number()
	.min(-180)
	.max(180)
	.openapi({ description: "Degrees, in [-180, 180].", example: 2.2945 });

function meters(description: string): z.ZodType<number> {
	return z
		.number()
		.min(-COORDINATE_LIMIT)
		.max(COORDINATE_LIMIT)
		.openapi({ description });
}

export const heightSchema: z.ZodType<number> = meters(
	"Meters above the WGS 84 ellipsoid, within ±1e9.",
);

export const llhPointSchema: z.ZodType<LlhPoint> = z
	.strictObject({
		latitude: latitudeSchema,
		longitude: longitudeSchema,
		height: heightSchema.default(0),
	})
	.openapi("LlhPoint");

export const ecefPointSchema: z.ZodType<EcefPoint> = z
	.strictObject({
		x: meters("Meters, within ±1e9."),
		y: meters("Meters, within ±1e9."),
		z: meters("Meters, within ±1e9."),
	})
	.openapi("EcefPoint");

export const enuPointSchema: z.ZodType<EnuPoint> = z
	.strictObject({
		east: meters("Meters, within ±1e9."),
		north: meters("Meters, within ±1e9."),
		up: meters("Meters, within ±1e9."),
	})
	.openapi("EnuPoint");
