import { describe, expect, test } from "bun:test";
import fc from "fast-check";
import {
	type InverseSolution,
	type Llh,
	sphericalInverse,
	WGS84,
} from "../../src/index.ts";
import {
	anyLatitude,
	expectAngleNear,
	expectAzimuth,
	expectNear,
	llh,
} from "./support.ts";

function at(latitude: number, longitude: number): Llh {
	return { latitude, longitude, height: 0 };
}

describe("sphericalInverse", () => {
	test("measures a quarter great circle along the equator as πR1/2", () => {
		const solution: InverseSolution = sphericalInverse(at(0, 0), at(0, 90));
		expectNear(solution.distance, (Math.PI * WGS84.meanRadius) / 2, 1e-3);
		expectAngleNear(solution.initialAzimuth, 90, 1e-9);
		expectAngleNear(solution.finalAzimuth, 90, 1e-9);
	});

	test("measures a 60° meridian arc as πR1/3", () => {
		const solution: InverseSolution = sphericalInverse(at(0, 0), at(60, 0));
		expectNear(solution.distance, (Math.PI * WGS84.meanRadius) / 3, 1e-3);
		expectAngleNear(solution.initialAzimuth, 0, 1e-9);
		expectAngleNear(solution.finalAzimuth, 0, 1e-9);
	});

	// Besides equal points, a pole under two longitudes and a parallel at ±180 are coincident.
	test("reports distance 0 and no azimuth for coincident points", () => {
		for (const [from, to] of [
			[at(-12.5, 72.25), at(-12.5, 72.25)],
			[at(90, 0), at(90, 45)],
			[at(-90, 10), at(-90, -120)],
			[at(40, 180), at(40, -180)],
		] as const) {
			expect(sphericalInverse(from, to)).toEqual({ distance: 0 });
		}
	});

	test("reports azimuths in [0, 360) unless the points coincide", () => {
		fc.assert(
			fc.property(
				llh(anyLatitude),
				llh(anyLatitude),
				(from: Llh, to: Llh): void => {
					const solution: InverseSolution = sphericalInverse(from, to);
					expect(Number.isFinite(solution.distance)).toBe(true);
					if (solution.distance === 0) {
						expect(solution).toEqual({ distance: 0 });
					} else {
						expectAzimuth(solution.initialAzimuth);
						expectAzimuth(solution.finalAzimuth);
					}
				},
			),
		);
	});
});
