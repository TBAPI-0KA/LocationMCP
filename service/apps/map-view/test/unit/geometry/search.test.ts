import { describe, expect, test } from "bun:test";
import { geodesicInverse } from "@location-mcp/geodesy";
import {
	type Bounds,
	MAX_SEARCH_RADIUS,
	searchCenter,
	searchRadius,
} from "../../../src/geometry/search.ts";
import type { LatLng } from "../../../src/scenes/scene.ts";

function distance(from: LatLng, to: LatLng): number {
	return geodesicInverse({ ...from, height: 0 }, { ...to, height: 0 }).distance;
}

function corners(bounds: Bounds): LatLng[] {
	return [
		{ latitude: bounds.south, longitude: bounds.west },
		{ latitude: bounds.south, longitude: bounds.east },
		{ latitude: bounds.north, longitude: bounds.west },
		{ latitude: bounds.north, longitude: bounds.east },
	];
}

describe("searchRadius", () => {
	test("reaches the farthest corner of the bounds, rounded up to whole meters", () => {
		const center: LatLng = { latitude: 48.85, longitude: 2.31 };
		const bounds: Bounds = {
			south: 48.84,
			west: 2.3,
			north: 48.88,
			east: 2.38,
		};
		const radius: number = searchRadius(center, bounds);
		expect(radius).toBe(
			Math.ceil(distance(center, { latitude: 48.88, longitude: 2.38 })),
		);
		for (const corner of corners(bounds)) {
			expect(radius).toBeGreaterThanOrEqual(distance(center, corner));
		}
	});

	test("measures a corner beyond the antimeridian the short way", () => {
		const center: LatLng = { latitude: -17, longitude: 179.5 };
		const radius: number = searchRadius(center, {
			south: -18,
			west: 178,
			north: -16,
			east: 182,
		});
		expect(radius).toBe(
			Math.ceil(distance(center, { latitude: -16, longitude: -178 })),
		);
		expect(radius).toBeLessThan(300_000);
	});

	test("stays within the tool's limit, even for an antipodal corner", () => {
		const center: LatLng = { latitude: 0, longitude: 0 };
		const radius: number = searchRadius(center, {
			south: -10,
			west: 170,
			north: 0,
			east: 180,
		});
		expect(radius).toBe(
			Math.ceil(distance(center, { latitude: 0, longitude: 180 })),
		);
		expect(radius).toBeLessThanOrEqual(MAX_SEARCH_RADIUS);
	});
});

describe("searchCenter", () => {
	test("brings the longitude into [-180, 180) by whole turns, and keeps the latitude", () => {
		expect(searchCenter({ latitude: -17, longitude: 181.5 })).toEqual({
			latitude: -17,
			longitude: -178.5,
		});
		expect(searchCenter({ latitude: 10, longitude: -540 })).toEqual({
			latitude: 10,
			longitude: -180,
		});
		expect(searchCenter({ latitude: 0, longitude: 180 })).toEqual({
			latitude: 0,
			longitude: -180,
		});
		expect(searchCenter({ latitude: 48.85, longitude: 2.31 })).toEqual({
			latitude: 48.85,
			longitude: 2.31,
		});
	});
});
