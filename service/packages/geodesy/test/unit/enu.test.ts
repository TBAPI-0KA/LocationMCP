import { describe, test } from "bun:test";
import fc from "fast-check";
import {
	type Ecef,
	type Enu,
	ecefToEnu,
	enuToEcef,
	enuToLlh,
	type Llh,
	llhToEcef,
	llhToEnu,
} from "../../src/index.ts";
import {
	anyLatitude,
	between,
	expectAngleNear,
	expectNear,
	height,
	llh,
	longitude,
} from "./support.ts";

// EPSG Guidance Note 7-2 (IOGP publication 373-7-2), worked example of method 9836,
// geocentric/topocentric conversions: the topocentric origin and the geocentric point.
const EPSG_9836_ORIGIN: Llh = { latitude: 55, longitude: 5, height: 200 };
const EPSG_9836_ECEF: Ecef = { x: 3771793.968, y: 140253.342, z: 5124304.349 };
const EPSG_9836_ENU: Enu = {
	east: -189013.869,
	north: -128642.04,
	up: -4220.171,
};

function expectEnuNear(actual: Enu, expected: Enu, tolerance: number): void {
	expectNear(actual.east, expected.east, tolerance);
	expectNear(actual.north, expected.north, tolerance);
	expectNear(actual.up, expected.up, tolerance);
}

describe("ecefToEnu and enuToEcef", () => {
	test("match the EPSG 9836 example within 1 mm", () => {
		expectEnuNear(
			ecefToEnu(EPSG_9836_ECEF, EPSG_9836_ORIGIN),
			EPSG_9836_ENU,
			1e-3,
		);
	});

	test("map the origin to 0 and the point 1000 m above it to up 1000 m", () => {
		const origin: Llh = { latitude: -40.5, longitude: 120.25, height: 40 };
		expectEnuNear(
			ecefToEnu(llhToEcef(origin), origin),
			{ east: 0, north: 0, up: 0 },
			1e-6,
		);
		expectEnuNear(
			ecefToEnu(llhToEcef({ ...origin, height: origin.height + 1000 }), origin),
			{ east: 0, north: 0, up: 1000 },
			1e-6,
		);
	});

	test("round-trip ENU within 0.1 mm around any origin", () => {
		const component: fc.Arbitrary<number> = fc.oneof(
			between(-1e9, 1e9),
			between(-1e5, 1e5),
		);
		fc.assert(
			fc.property(
				fc.record({ east: component, north: component, up: component }),
				llh(anyLatitude),
				(point: Enu, origin: Llh): void => {
					expectEnuNear(
						ecefToEnu(enuToEcef(point, origin), origin),
						point,
						1e-4,
					);
				},
			),
		);
	});
});

describe("llhToEnu and enuToLlh", () => {
	// Through the ENU frame a point picks up absolute rounding of a few nanometers, which exceeds
	// 1e-9° of longitude within about 400 m of the polar axis, so points stay outside the polar
	// caps beyond ±89.9°. The ECEF round trip keeps x and y in proportion and covers the caps.
	test("round-trip LLH within 1e-9° and 0.1 mm around any origin", () => {
		fc.assert(
			fc.property(
				fc.record({ latitude: between(-89.9, 89.9), longitude, height }),
				llh(anyLatitude),
				(point: Llh, origin: Llh): void => {
					const result: Llh = enuToLlh(llhToEnu(point, origin), origin);
					expectNear(result.latitude, point.latitude, 1e-9);
					expectAngleNear(result.longitude, point.longitude, 1e-9);
					expectNear(result.height, point.height, 1e-4);
				},
			),
		);
	});
});
