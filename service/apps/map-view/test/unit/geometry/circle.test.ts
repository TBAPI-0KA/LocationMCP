import { describe, expect, test } from "bun:test";
import { geodesicInverse, type InverseSolution } from "@location-mcp/geodesy";
import { geodesicCircle } from "../../../src/geometry/circle.ts";
import type { LatLng } from "../../../src/scenes/scene.ts";

function distance(from: LatLng, to: LatLng): InverseSolution {
	return geodesicInverse({ ...from, height: 0 }, { ...to, height: 0 });
}

describe("geodesicCircle", () => {
	test("has 72 vertices at the radius, every 5 degrees of azimuth", () => {
		const center: LatLng = { latitude: 48.8566, longitude: 2.3522 };
		const vertices: LatLng[] = geodesicCircle(center, 5000);
		expect(vertices).toHaveLength(72);
		vertices.forEach((vertex: LatLng, index: number): void => {
			const solution: InverseSolution = distance(center, vertex);
			expect(Math.abs(solution.distance - 5000)).toBeLessThanOrEqual(0.001);
			expect(solution.initialAzimuth ?? Number.NaN).toBeCloseTo(index * 5, 6);
		});
	});

	test("keeps a circle across the antimeridian in one piece", () => {
		const center: LatLng = { latitude: -17.7134, longitude: 179.9 };
		const vertices: LatLng[] = geodesicCircle(center, 50_000);
		for (const vertex of vertices) {
			expect(Math.abs(vertex.longitude - center.longitude)).toBeLessThan(1);
			expect(
				Math.abs(distance(center, vertex).distance - 50_000),
			).toBeLessThanOrEqual(0.001);
		}
		expect(
			vertices.some((vertex: LatLng): boolean => vertex.longitude > 180),
		).toBe(true);
	});
});
