import { z } from "@hono/zod-openapi";
import {
	cursorSchema,
	idSchema,
	pageLimitSchema,
	timestampSchema,
} from "./common.ts";
import {
	heightSchema,
	latitudeSchema,
	longitudeSchema,
} from "./coordinates.ts";

export interface Place {
	id: string;
	name: string;
	description?: string | undefined;
	latitude: number;
	longitude: number;
	height: number;
	tags: string[];
	createdAt: string;
	updatedAt: string;
}

export interface PlaceCreate {
	name: string;
	description?: string | undefined;
	latitude: number;
	longitude: number;
	height: number;
	tags: string[];
}

export interface PlacePatch {
	name?: string | undefined;
	description?: string | null | undefined;
	latitude?: number | undefined;
	longitude?: number | undefined;
	height?: number | undefined;
	tags?: string[] | undefined;
}

export interface PlaceIdParams {
	id: string;
}

export interface PlaceListQuery {
	limit: number;
	cursor?: string | undefined;
}

export interface PlaceList {
	items: Place[];
	nextCursor?: string | undefined;
}

export interface NearbyQuery {
	latitude: number;
	longitude: number;
	radius: number;
	limit: number;
}

export interface NearbyPlace {
	place: Place;
	distance: number;
}

export interface NearbyPlaceList {
	items: NearbyPlace[];
}

const nameSchema: z.ZodType<string> = z
	.string()
	.trim()
	.min(1)
	.max(100)
	.openapi({
		description:
			"1 to 100 characters once surrounding whitespace is trimmed; unique regardless of case.",
		example: "Eiffel Tower",
	});

const descriptionSchema: z.ZodType<string> = z.string().max(1000);

const tagsSchema: z.ZodType<string[]> = z
	.array(z.string().min(1).max(50))
	.max(20)
	.openapi({ example: ["landmark"] });

export const placeSchema: z.ZodType<Place> = z
	.object({
		id: idSchema,
		name: nameSchema,
		description: descriptionSchema.optional(),
		latitude: latitudeSchema,
		longitude: longitudeSchema,
		height: heightSchema,
		tags: tagsSchema,
		createdAt: timestampSchema,
		updatedAt: timestampSchema,
	})
	.openapi("Place");

export const placeCreateSchema: z.ZodType<PlaceCreate> = z
	.strictObject({
		name: nameSchema,
		description: descriptionSchema.optional(),
		latitude: latitudeSchema,
		longitude: longitudeSchema,
		height: heightSchema.default(0),
		tags: tagsSchema.default([]),
	})
	.openapi("PlaceCreate");

/** At least one member; a null `description` removes it. */
export const placePatchSchema: z.ZodType<PlacePatch> = z
	.strictObject({
		name: nameSchema.optional(),
		description: descriptionSchema.nullable().optional(),
		latitude: latitudeSchema.optional(),
		longitude: longitudeSchema.optional(),
		height: heightSchema.optional(),
		tags: tagsSchema.optional(),
	})
	.refine(
		(patch: PlacePatch): boolean =>
			Object.values(patch).some(
				(value: unknown): boolean => value !== undefined,
			),
		{ error: "at least one member is required" },
	)
	.openapi("PlacePatch");

export const placeIdParamsSchema: z.ZodType<PlaceIdParams> = z.object({
	id: idSchema.openapi({ param: { name: "id", in: "path" } }),
});

export const placeListQuerySchema: z.ZodType<PlaceListQuery> = z.object({
	limit: pageLimitSchema,
	cursor: cursorSchema.optional(),
});

export const placeListSchema: z.ZodType<PlaceList> = z
	.object({ items: z.array(placeSchema), nextCursor: cursorSchema.optional() })
	.openapi("PlaceList");

export const nearbyQuerySchema: z.ZodType<NearbyQuery> = z.object({
	latitude: z.coerce.number().min(-90).max(90),
	longitude: z.coerce.number().min(-180).max(180),
	radius: z.coerce
		.number()
		.gt(0)
		.openapi({ description: "Meters, more than 0." }),
	limit: pageLimitSchema,
});

export const nearbyPlaceListSchema: z.ZodType<NearbyPlaceList> = z
	.object({
		items: z.array(
			z
				.object({
					place: placeSchema,
					distance: z.number().min(0).openapi({ description: "Meters." }),
				})
				.openapi("NearbyPlace"),
		),
	})
	.openapi("NearbyPlaceList");
