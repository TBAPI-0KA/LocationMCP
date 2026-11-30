import { describe, expect, test } from "bun:test";
import {
	nearbyPlaceListSchema,
	nearbyQuerySchema,
	type PlaceCreate,
	type PlaceListQuery,
	placeCreateSchema,
	placeIdParamsSchema,
	placeListQuerySchema,
	placeListSchema,
	placePatchSchema,
	placeSchema,
} from "../../src/index.ts";
import { issuePaths } from "./support.ts";

const PLACE: object = {
	id: Bun.randomUUIDv7(),
	name: "Louvre",
	latitude: 48.86,
	longitude: 2.34,
	height: 35,
	tags: ["museum"],
	createdAt: "2026-03-14T09:26:53.589Z",
	updatedAt: "2026-03-14T09:26:53.589Z",
};

describe("placeSchema", () => {
	test("parses a place without description", () => {
		expect(placeSchema.parse(PLACE)).toEqual(PLACE as never);
	});

	test("parses a place with description", () => {
		const place: object = { ...PLACE, description: "Art" };
		expect(placeSchema.parse(place)).toEqual(place as never);
	});

	test("does not accept a null description", () => {
		expect(issuePaths(placeSchema, { ...PLACE, description: null })).toEqual([
			"description",
		]);
	});
});

describe("placeCreateSchema", () => {
	test("defaults height and tags, and trims the name", () => {
		const place: PlaceCreate = placeCreateSchema.parse({
			name: "  Eiffel Tower ",
			latitude: 48.85,
			longitude: 2.29,
		});
		expect(place).toEqual({
			name: "Eiffel Tower",
			latitude: 48.85,
			longitude: 2.29,
			height: 0,
			tags: [],
		});
	});

	test("name length limits apply after trimming", () => {
		const base: object = { latitude: 0, longitude: 0 };
		expect(issuePaths(placeCreateSchema, { ...base, name: "   " })).toEqual([
			"name",
		]);
		expect(
			placeCreateSchema.safeParse({ ...base, name: "a".repeat(100) }).success,
		).toBe(true);
		expect(
			issuePaths(placeCreateSchema, { ...base, name: "a".repeat(101) }),
		).toEqual(["name"]);
		expect(
			placeCreateSchema.safeParse({ ...base, name: ` ${"a".repeat(100)} ` })
				.success,
		).toBe(true);
	});

	test("description at most 1000 characters", () => {
		const base: object = { name: "x", latitude: 0, longitude: 0 };
		expect(
			placeCreateSchema.safeParse({ ...base, description: "d".repeat(1000) })
				.success,
		).toBe(true);
		expect(
			issuePaths(placeCreateSchema, { ...base, description: "d".repeat(1001) }),
		).toEqual(["description"]);
	});

	test("at most 20 tags of 1 to 50 characters", () => {
		const base: object = { name: "x", latitude: 0, longitude: 0 };
		const tags: string[] = Array.from(
			{ length: 20 },
			(_: unknown, i: number): string => `t${String(i)}`,
		);
		expect(placeCreateSchema.safeParse({ ...base, tags }).success).toBe(true);
		expect(
			issuePaths(placeCreateSchema, { ...base, tags: [...tags, "extra"] }),
		).toEqual(["tags"]);
		expect(issuePaths(placeCreateSchema, { ...base, tags: [""] })).toEqual([
			"tags.0",
		]);
		expect(
			issuePaths(placeCreateSchema, { ...base, tags: ["t".repeat(51)] }),
		).toEqual(["tags.0"]);
	});

	test("validates coordinates and rejects unknown members", () => {
		expect(
			issuePaths(placeCreateSchema, { name: "x", latitude: 91, longitude: 0 }),
		).toEqual(["latitude"]);
		expect(
			issuePaths(placeCreateSchema, {
				name: "x",
				latitude: 0,
				longitude: 0,
				id: "1",
			}),
		).toEqual([""]);
	});
});

describe("placePatchSchema", () => {
	test("accepts any single member", () => {
		expect(placePatchSchema.parse({ height: 5 })).toEqual({ height: 5 });
		expect(placePatchSchema.parse({ tags: [] })).toEqual({ tags: [] });
	});

	test("null removes the description", () => {
		expect(placePatchSchema.parse({ description: null })).toEqual({
			description: null,
		});
	});

	test("rejects an empty patch", () => {
		expect(issuePaths(placePatchSchema, {})).toEqual([""]);
	});

	test("rejects unknown members and a null name", () => {
		expect(issuePaths(placePatchSchema, { id: "x", height: 1 })).toEqual([""]);
		expect(issuePaths(placePatchSchema, { name: null })).toEqual(["name"]);
	});

	test("applies no defaults", () => {
		expect(placePatchSchema.parse({ name: " a " })).toEqual({ name: "a" });
	});
});

describe("placeIdParamsSchema", () => {
	test("needs a UUID id", () => {
		expect(
			placeIdParamsSchema.safeParse({ id: Bun.randomUUIDv7() }).success,
		).toBe(true);
		expect(issuePaths(placeIdParamsSchema, { id: "not-a-uuid" })).toEqual([
			"id",
		]);
	});
});

describe("placeListQuerySchema", () => {
	test("limit defaults to 50 and the cursor is optional", () => {
		const query: PlaceListQuery = placeListQuerySchema.parse({});
		expect(query).toEqual({ limit: 50 });
	});

	test("coerces the limit and bounds it to 1..100", () => {
		expect(placeListQuerySchema.parse({ limit: "2", cursor: "abc" })).toEqual({
			limit: 2,
			cursor: "abc",
		});
		expect(issuePaths(placeListQuerySchema, { limit: "0" })).toEqual(["limit"]);
		expect(issuePaths(placeListQuerySchema, { limit: "101" })).toEqual([
			"limit",
		]);
		expect(issuePaths(placeListQuerySchema, { cursor: "" })).toEqual([
			"cursor",
		]);
	});
});

describe("placeListSchema", () => {
	test("nextCursor is absent on the last page", () => {
		expect(placeListSchema.parse({ items: [PLACE] })).toEqual({
			items: [PLACE],
		} as never);
		expect(
			placeListSchema.parse({ items: [], nextCursor: "c" }).nextCursor,
		).toBe("c");
	});
});

describe("nearbyQuerySchema", () => {
	test("coerces query strings and defaults the limit", () => {
		expect(
			nearbyQuerySchema.parse({
				latitude: "48.85",
				longitude: "2.29",
				radius: "500",
			}),
		).toEqual({ latitude: 48.85, longitude: 2.29, radius: 500, limit: 50 });
	});

	test("radius must be more than 0", () => {
		const base: object = { latitude: "0", longitude: "0" };
		expect(issuePaths(nearbyQuerySchema, { ...base, radius: "0" })).toEqual([
			"radius",
		]);
		expect(issuePaths(nearbyQuerySchema, { ...base, radius: "-1" })).toEqual([
			"radius",
		]);
		expect(issuePaths(nearbyQuerySchema, { ...base })).toEqual(["radius"]);
		expect(
			nearbyQuerySchema.safeParse({ ...base, radius: "0.001" }).success,
		).toBe(true);
	});

	test("radius at most 2.1e7 meters, just above the longest geodesic", () => {
		const base: object = { latitude: "0", longitude: "0" };
		expect(
			nearbyQuerySchema.safeParse({ ...base, radius: "21000000" }).success,
		).toBe(true);
		for (const radius of ["21000000.001", "1e300"]) {
			expect(issuePaths(nearbyQuerySchema, { ...base, radius })).toEqual([
				"radius",
			]);
		}
	});

	test("validates the coordinates", () => {
		expect(
			issuePaths(nearbyQuerySchema, {
				latitude: "91",
				longitude: "181",
				radius: "1",
			}),
		).toEqual(["latitude", "longitude"]);
	});
});

describe("nearbyPlaceListSchema", () => {
	test("items hold the place and its distance", () => {
		const list: object = { items: [{ place: PLACE, distance: 1000.5 }] };
		expect(nearbyPlaceListSchema.parse(list)).toEqual(list as never);
		expect(
			issuePaths(nearbyPlaceListSchema, {
				items: [{ place: PLACE, distance: -1 }],
			}),
		).toEqual(["items.0.distance"]);
	});
});
