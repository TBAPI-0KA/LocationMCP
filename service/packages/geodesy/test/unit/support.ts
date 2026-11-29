import { expect } from "bun:test";
import fc from "fast-check";
import { geodesicDirect, type Llh } from "../../src/index.ts";

/**
 * Doubles in [min, max]. fc.double spreads its values over the binary representations, which
 * favours magnitudes near zero and the bounds; evenly spread values cover the interior as well.
 */
export function between(min: number, max: number): fc.Arbitrary<number> {
	return fc.oneof(
		fc
			.maxSafeNat()
			.map(
				(step: number): number =>
					min + ((max - min) * step) / Number.MAX_SAFE_INTEGER,
			),
		fc.double({ min, max, noNaN: true }),
	);
}

/** Latitudes strictly between −90 and 90. */
export const latitude: fc.Arbitrary<number> = between(-90, 90).filter(
	(value: number): boolean => Math.abs(value) < 90,
);

/** Latitudes in [−90, 90], the poles included. */
export const anyLatitude: fc.Arbitrary<number> = fc.oneof(
	between(-90, 90),
	fc.constantFrom(-90, 90),
);

/** Longitudes in [−180, 180]; random pairs fall on both sides of the antimeridian. */
export const longitude: fc.Arbitrary<number> = between(-180, 180);

/** Heights from −10 km to 1000 km. */
export const height: fc.Arbitrary<number> = between(-10_000, 1_000_000);

export function llh(latitudes: fc.Arbitrary<number>): fc.Arbitrary<Llh> {
	return fc.record({ latitude: latitudes, longitude, height });
}

/**
 * Star-shaped polygons of 3 to 12 vertices at equally spaced azimuths from a center anywhere,
 * the poles included, and 10 km to 2000 km from it: simple, and over 1e8 m² in area, so that the
 * absolute rounding of the area stays far below 1e-9 relative.
 */
export const polygon: fc.Arbitrary<Llh[]> = fc
	.tuple(
		llh(anyLatitude),
		between(0, 360),
		fc.array(between(10_000, 2_000_000), { minLength: 3, maxLength: 12 }),
	)
	.map(([center, start, distances]: [Llh, number, number[]]): Llh[] =>
		distances.map(
			(distance: number, index: number): Llh =>
				geodesicDirect(
					center,
					start + (index * 360) / distances.length,
					distance,
				).point,
		),
	);

/** The difference between two angles in degrees, modulo 360, in [0, 180]. */
export function angleDifference(a: number, b: number): number {
	const difference: number = Math.abs(a - b) % 360;
	return Math.min(difference, 360 - difference);
}

export function expectNear(
	actual: number,
	expected: number,
	tolerance: number,
): void {
	expect(Math.abs(actual - expected)).toBeLessThanOrEqual(tolerance);
}

/** Expects an angle in degrees within the tolerance of the expected one, modulo 360. */
export function expectAngleNear(
	actual: number | undefined,
	expected: number,
	tolerance: number,
): void {
	expect(actual).toBeNumber();
	expect(angleDifference(actual ?? Number.NaN, expected)).toBeLessThanOrEqual(
		tolerance,
	);
}

/** Expects an azimuth in [0, 360). */
export function expectAzimuth(actual: number | undefined): void {
	expect(actual).toBeNumber();
	expect(actual).toBeGreaterThanOrEqual(0);
	expect(actual).toBeLessThan(360);
}

/** Expects a value within the tolerance of the expected one, relative to the expected one. */
export function expectRelativelyNear(
	actual: number,
	expected: number,
	tolerance: number,
): void {
	expect(Math.abs(actual - expected)).toBeLessThanOrEqual(
		tolerance * Math.abs(expected),
	);
}
