import { describe, test } from "bun:test";
import { chordDistance, llhToEcef, WGS84 } from "../../src/index.ts";
import { expectNear } from "./support.ts";

describe("chordDistance", () => {
	test("is a√2 between (0°, 0°) and (0°, 90°) on the ellipsoid", () => {
		expectNear(
			chordDistance(
				llhToEcef({ latitude: 0, longitude: 0, height: 0 }),
				llhToEcef({ latitude: 0, longitude: 90, height: 0 }),
			),
			WGS84.a * Math.SQRT2,
			1e-6,
		);
	});

	test("is the height difference along one normal", () => {
		expectNear(
			chordDistance(
				llhToEcef({ latitude: 30, longitude: 60, height: 0 }),
				llhToEcef({ latitude: 30, longitude: 60, height: 250 }),
			),
			250,
			1e-6,
		);
	});
});
