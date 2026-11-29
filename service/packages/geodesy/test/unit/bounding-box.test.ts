import { describe, expect, test } from "bun:test";
import fc from "fast-check";
import {
	type BoundingBox,
	boundingBox,
	type DegreeRange,
	geodesicDirect,
	type Llh,
} from "../../src/index.ts";
import { anyLatitude, between, llh } from "./support.ts";

function at(latitude: number, longitude: number): Llh {
	return { latitude, longitude, height: 0 };
}

function inRange(value: number, range: DegreeRange): boolean {
	return value >= range.min && value <= range.max;
}

function contains(box: BoundingBox, point: Llh): boolean {
	return (
		inRange(point.latitude, box.latitudes) &&
		box.longitudes.some((range: DegreeRange): boolean =>
			inRange(point.longitude, range),
		)
	);
}

describe("boundingBox", () => {
	// A point reached by following a geodesic for at most the radius lies within the radius.
	test("contains every point within the radius", () => {
		fc.assert(
			fc.property(
				llh(anyLatitude),
				between(1, 10_000_000),
				between(0, 360),
				between(0, 1),
				(
					center: Llh,
					radius: number,
					azimuth: number,
					fraction: number,
				): void => {
					const point: Llh = geodesicDirect(
						center,
						azimuth,
						radius * fraction,
					).point;
					expect(contains(boundingBox(center, radius), point)).toBe(true);
				},
			),
		);
	});

	// On the equator the meridian and the equator follow the smallest radii the box assumes.
	test("contains the points at the full radius where the bounds are tight", () => {
		for (const radius of [1, 1000, 250_000]) {
			const center: Llh = at(0, 0);
			const box: BoundingBox = boundingBox(center, radius);
			for (const azimuth of [0, 90, 180, 270]) {
				expect(
					contains(box, geodesicDirect(center, azimuth, radius).point),
				).toBe(true);
			}
		}
	});

	test("has one longitude range away from the antimeridian and the poles", () => {
		const box: BoundingBox = boundingBox(at(48.8584, 2.2945), 1000);
		expect(box.longitudes).toHaveLength(1);
		expect(box.latitudes.min).toBeLessThan(48.8584);
		expect(box.latitudes.max).toBeGreaterThan(48.8584);
		expect(box.latitudes.max - box.latitudes.min).toBeLessThan(0.02);
		expect(box.longitudes[0].min).toBeLessThan(2.2945);
		expect(box.longitudes[0].max).toBeGreaterThan(2.2945);
		expect(box.longitudes[0].max - box.longitudes[0].min).toBeLessThan(0.03);
	});

	test("splits the longitudes in two across the antimeridian", () => {
		for (const longitude of [179.9, -179.9]) {
			const box: BoundingBox = boundingBox(at(10, longitude), 20_000);
			expect(box.longitudes).toHaveLength(2);
			expect(box.longitudes[0].max).toBe(180);
			expect(box.longitudes.at(-1)?.min).toBe(-180);
			expect(contains(box, at(10, 179.95))).toBe(true);
			expect(contains(box, at(10, -179.95))).toBe(true);
			expect(contains(box, at(10, 0))).toBe(false);
		}
	});

	test("covers every longitude when the radius reaches a pole", () => {
		for (const [center, radius] of [
			[at(89.99, 30), 2000],
			[at(-89.5, -60), 60_000],
			[at(90, 0), 1],
		] as const) {
			expect(boundingBox(center, radius).longitudes).toEqual([
				{ min: -180, max: 180 },
			]);
		}
		expect(boundingBox(at(89.99, 30), 2000).latitudes.max).toBe(90);
	});

	test("covers every longitude when the half-width reaches 180°", () => {
		const box: BoundingBox = boundingBox(at(0, 0), 19_000_000);
		expect(box.longitudes).toEqual([{ min: -180, max: 180 }]);
		expect(box.latitudes).toEqual({ min: -90, max: 90 });
	});
});
