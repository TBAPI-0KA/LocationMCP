import { describe, expect, test } from "bun:test";
import { geodesicInverse, type InverseSolution } from "@location-mcp/geodesy";
import { geodesicPath, geodesicTrack } from "../../../src/geometry/paths.ts";
import type { LatLng } from "../../../src/scenes/scene.ts";

function inverse(from: LatLng, to: LatLng): InverseSolution {
	return geodesicInverse({ ...from, height: 0 }, { ...to, height: 0 });
}

describe("geodesicPath", () => {
	const from: LatLng = { latitude: 48.8566, longitude: 2.3522 };
	const to: LatLng = { latitude: 40.7128, longitude: -74.006 };

	test("places every vertex on the geodesic, at its step's distance from the start", () => {
		const total: number = inverse(from, to).distance;
		const vertices: LatLng[] = geodesicPath(from, to);
		const segments: number = vertices.length - 1;
		expect(total).toBeGreaterThan(5_000_000);
		vertices.forEach((vertex: LatLng, index: number): void => {
			expect(
				Math.abs(inverse(from, vertex).distance - (total * index) / segments),
			).toBeLessThanOrEqual(0.001);
		});
	});

	test("starts at the start, ends at the end, and keeps segments within 100 km", () => {
		const vertices: LatLng[] = geodesicPath(from, to);
		expect(vertices[0]).toEqual(from);
		expect(vertices.at(-1)).toEqual(to);
		let previous: LatLng = from;
		for (const vertex of vertices.slice(1)) {
			expect(inverse(previous, vertex).distance).toBeLessThanOrEqual(100_000);
			previous = vertex;
		}
	});

	test("takes one segment for a path shorter than 100 km", () => {
		const end: LatLng = { latitude: 48.9, longitude: 2.4 };
		expect(geodesicPath(from, end)).toEqual([from, end]);
	});

	test("spans 20 degrees across the antimeridian from longitude 170 to -170", () => {
		const vertices: LatLng[] = geodesicPath(
			{ latitude: 0, longitude: 170 },
			{ latitude: 0, longitude: -170 },
		);
		expect(vertices[0]?.longitude).toBe(170);
		expect(vertices.at(-1)?.longitude).toBeCloseTo(190, 9);
		for (let index: number = 1; index < vertices.length; index++) {
			expect(
				(vertices[index]?.longitude ?? 0) -
					(vertices[index - 1]?.longitude ?? 0),
			).toBeGreaterThan(0);
		}
	});

	test("has its two ends for a path of zero length", () => {
		expect(geodesicPath(from, { ...from })).toEqual([from, from]);
	});
});

describe("geodesicTrack", () => {
	const origin: LatLng = { latitude: 0, longitude: 0 };

	test("follows the azimuth past the antipode, in steps of at most 100 km", () => {
		const vertices: LatLng[] = geodesicTrack(origin, 90, 25_000_000);
		expect(vertices.at(-1)?.longitude).toBeCloseTo(224.579, 2);
		vertices.slice(1).forEach((vertex: LatLng, index: number): void => {
			const previous: LatLng = vertices[index] ?? origin;
			expect(inverse(previous, vertex).distance).toBeLessThanOrEqual(
				100_000.001,
			);
		});
	});

	test("has its two ends for a distance of zero", () => {
		expect(geodesicTrack(origin, 45, 0)).toEqual([origin, origin]);
	});
});
