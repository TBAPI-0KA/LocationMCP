import { describe, expect, test } from "bun:test";
import fc from "fast-check";
import {
	type Ecef,
	ecefToLlh,
	type Llh,
	llhToEcef,
	WGS84,
} from "../../src/index.ts";
import {
	between,
	expectAngleNear,
	expectNear,
	latitude,
	llh,
} from "./support.ts";

const ARC_SECOND: number = 1 / 3600;

function dms(degrees: number, minutes: number, seconds: number): number {
	return degrees + minutes / 60 + seconds * ARC_SECOND;
}

// EPSG Guidance Note 7-2 (IOGP publication 373-7-2), worked example of method 9602,
// geographic/geocentric conversions: a North Sea point on WGS 84.
const EPSG_9602_LLH: Llh = {
	latitude: dms(53, 48, 33.82),
	longitude: dms(2, 7, 46.38),
	height: 73,
};
const EPSG_9602_ECEF: Ecef = { x: 3771793.968, y: 140253.342, z: 5124304.349 };

describe("llhToEcef", () => {
	test("matches the EPSG 9602 example within 1 mm", () => {
		const point: Ecef = llhToEcef(EPSG_9602_LLH);
		expectNear(point.x, EPSG_9602_ECEF.x, 1e-3);
		expectNear(point.y, EPSG_9602_ECEF.y, 1e-3);
		expectNear(point.z, EPSG_9602_ECEF.z, 1e-3);
	});

	test("puts the equator at the prime meridian at x = a within 1e-9 m", () => {
		const point: Ecef = llhToEcef({ latitude: 0, longitude: 0, height: 0 });
		expectNear(point.x, WGS84.a, 1e-9);
		expectNear(point.y, 0, 1e-9);
		expectNear(point.z, 0, 1e-9);
	});
});

describe("ecefToLlh", () => {
	test("matches the EPSG 9602 example within 0.001″ and 1 mm", () => {
		const point: Llh = ecefToLlh(EPSG_9602_ECEF);
		expectNear(point.latitude, EPSG_9602_LLH.latitude, 0.001 * ARC_SECOND);
		expectNear(point.longitude, EPSG_9602_LLH.longitude, 0.001 * ARC_SECOND);
		expectNear(point.height, EPSG_9602_LLH.height, 1e-3);
	});

	test("puts the polar axis at latitude 90 and longitude 0", () => {
		const point: Llh = ecefToLlh({ x: 0, y: 0, z: WGS84.b + 100 });
		expect(point.latitude).toBe(90);
		expect(point.longitude).toBe(0);
		expectNear(point.height, 100, 1e-6);
	});

	// The center lies on the normal of either pole, b below it.
	test("gives finite coordinates at the Earth's center", () => {
		const point: Llh = ecefToLlh({ x: 0, y: 0, z: 0 });
		expect(Number.isFinite(point.latitude)).toBe(true);
		expect(Number.isFinite(point.longitude)).toBe(true);
		expectNear(point.height, -WGS84.b, 1e-6);
	});

	test("gives finite coordinates for components within ±1e9 m", () => {
		// The second range reaches inside the evolute, within about 43 km of the center.
		const component: fc.Arbitrary<number> = fc.oneof(
			between(-1e9, 1e9),
			between(-1e5, 1e5),
		);
		fc.assert(
			fc.property(
				fc.record({ x: component, y: component, z: component }),
				(point: Ecef): void => {
					const result: Llh = ecefToLlh(point);
					expect(Number.isFinite(result.latitude)).toBe(true);
					expect(Number.isFinite(result.longitude)).toBe(true);
					expect(Number.isFinite(result.height)).toBe(true);
				},
			),
		);
	});

	test("round-trips LLH within 1e-9° and 0.1 mm", () => {
		fc.assert(
			fc.property(llh(latitude), (point: Llh): void => {
				const result: Llh = ecefToLlh(llhToEcef(point));
				expectNear(result.latitude, point.latitude, 1e-9);
				expectAngleNear(result.longitude, point.longitude, 1e-9);
				expectNear(result.height, point.height, 1e-4);
			}),
		);
	});
});
