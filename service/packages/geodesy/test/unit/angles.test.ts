import { describe, expect, test } from "bun:test";
import { atan2d, toAzimuth } from "../../src/angles.ts";

describe("atan2d", () => {
	test("is exact at the quadrant boundaries and stays within [−180, 180]", () => {
		expect(atan2d(1, 0)).toBe(90);
		expect(atan2d(-1, 0)).toBe(-90);
		expect(atan2d(0, -1)).toBe(180);
		expect(atan2d(-0, -1)).toBe(-180);
	});
});

describe("toAzimuth", () => {
	test("keeps [0, 180] and turns negative angles by 360", () => {
		expect(toAzimuth(90)).toBe(90);
		expect(toAzimuth(180)).toBe(180);
		expect(toAzimuth(-90)).toBe(270);
		expect(toAzimuth(-180)).toBe(180);
	});

	test("maps zero of either sign, and a negative angle that rounds to 360, to 0", () => {
		expect(toAzimuth(0)).toBe(0);
		expect(toAzimuth(-0)).toBe(0);
		expect(toAzimuth(-1e-15)).toBe(0);
	});
});
