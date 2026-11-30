import { describe, expect, test } from "bun:test";
import {
	areaRequestSchema,
	areaResultSchema,
	type DistanceRequest,
	destinationRequestSchema,
	destinationResultSchema,
	distanceRequestSchema,
	distanceResultSchema,
} from "../../src/index.ts";
import { issuePaths } from "./support.ts";

const A: object = { latitude: 0, longitude: 0 };
const B: object = { latitude: 0, longitude: 90 };
const C: object = { latitude: 90, longitude: 0 };

describe("distanceRequestSchema", () => {
	test("method defaults to geodesic and heights to 0", () => {
		const request: DistanceRequest = distanceRequestSchema.parse({
			from: A,
			to: B,
		});
		expect(request.method).toBe("geodesic");
		expect(request.from.height).toBe(0);
	});

	test("accepts each method and rejects others", () => {
		for (const method of ["geodesic", "haversine", "chord"]) {
			expect(
				distanceRequestSchema.safeParse({ from: A, to: B, method }).success,
			).toBe(true);
		}
		expect(
			issuePaths(distanceRequestSchema, { from: A, to: B, method: "vincenty" }),
		).toEqual(["method"]);
	});

	test("validates points and rejects unknown members", () => {
		expect(
			issuePaths(distanceRequestSchema, {
				from: { latitude: 100, longitude: 0 },
				to: B,
			}),
		).toEqual(["from.latitude"]);
		expect(issuePaths(distanceRequestSchema, { from: A })).toEqual(["to"]);
		expect(
			issuePaths(distanceRequestSchema, { from: A, to: B, extra: 1 }),
		).toEqual([""]);
	});
});

describe("distanceResultSchema", () => {
	test("azimuths are optional and within [0, 360)", () => {
		expect(
			distanceResultSchema.parse({ distance: 0, method: "chord" }),
		).toEqual({ distance: 0, method: "chord" });
		expect(
			distanceResultSchema.safeParse({
				distance: 1,
				method: "geodesic",
				initialAzimuth: 0,
				finalAzimuth: 359.9,
			}).success,
		).toBe(true);
		expect(
			issuePaths(distanceResultSchema, {
				distance: 1,
				method: "geodesic",
				initialAzimuth: 360,
			}),
		).toEqual(["initialAzimuth"]);
	});
});

describe("destinationRequestSchema", () => {
	test("accepts the azimuth and distance boundaries", () => {
		expect(
			destinationRequestSchema.safeParse({ origin: A, azimuth: 0, distance: 0 })
				.success,
		).toBe(true);
		expect(
			destinationRequestSchema.safeParse({
				origin: A,
				azimuth: 359.999,
				distance: 1e9,
			}).success,
		).toBe(true);
	});

	test("rejects a distance beyond 1e9 meters", () => {
		for (const distance of [1e9 + 1, 1e308]) {
			expect(
				issuePaths(destinationRequestSchema, {
					origin: A,
					azimuth: 0,
					distance,
				}),
			).toEqual(["distance"]);
		}
	});

	test("rejects an azimuth outside [0, 360), a negative distance and unknown members", () => {
		expect(
			issuePaths(destinationRequestSchema, {
				origin: A,
				azimuth: 360,
				distance: 1,
			}),
		).toEqual(["azimuth"]);
		expect(
			issuePaths(destinationRequestSchema, {
				origin: A,
				azimuth: -1,
				distance: 1,
			}),
		).toEqual(["azimuth"]);
		expect(
			issuePaths(destinationRequestSchema, {
				origin: A,
				azimuth: 0,
				distance: -1,
			}),
		).toEqual(["distance"]);
		expect(
			issuePaths(destinationRequestSchema, {
				origin: A,
				azimuth: 0,
				distance: 1,
				extra: 1,
			}),
		).toEqual([""]);
	});
});

describe("destinationResultSchema", () => {
	test("carries the point and the final azimuth", () => {
		const result: object = {
			point: { latitude: 1, longitude: 2, height: 120 },
			finalAzimuth: 10,
		};
		expect(destinationResultSchema.parse(result)).toEqual(result as never);
	});
});

describe("areaRequestSchema", () => {
	test("needs at least 3 vertices", () => {
		expect(areaRequestSchema.safeParse({ vertices: [A, B, C] }).success).toBe(
			true,
		);
		expect(issuePaths(areaRequestSchema, { vertices: [A, B] })).toEqual([
			"vertices",
		]);
		expect(
			issuePaths(areaRequestSchema, {
				vertices: [A, B, { latitude: 91, longitude: 0 }],
			}),
		).toEqual(["vertices.2.latitude"]);
	});
});

describe("areaResultSchema", () => {
	test("area and perimeter are non-negative", () => {
		expect(areaResultSchema.safeParse({ area: 1, perimeter: 2 }).success).toBe(
			true,
		);
		expect(issuePaths(areaResultSchema, { area: -1, perimeter: 2 })).toEqual([
			"area",
		]);
	});
});
