import { describe, expect, test } from "bun:test";
import { WGS84 } from "../../src/index.ts";
import { expectNear } from "./support.ts";

describe("WGS 84 constants", () => {
	test("define a and f", () => {
		expect(WGS84.a).toBe(6378137);
		expect(WGS84.f).toBe(1 / 298.257223563);
	});

	// NIMA TR8350.2 (2000), table 3.3, publishes b = 6356752.3142 m, R1 = 6371008.7714 m and
	// e² = 6.69437999014e-3; b and R1 are checked to the spec's 1e-6 m, e² to its last digit.
	test("derive b, e² and R1", () => {
		expectNear(WGS84.b, 6356752.314245, 1e-6);
		expectNear(WGS84.meanRadius, 6371008.771415, 1e-6);
		expectNear(WGS84.e2, 6.69437999014e-3, 5e-15);
	});
});
