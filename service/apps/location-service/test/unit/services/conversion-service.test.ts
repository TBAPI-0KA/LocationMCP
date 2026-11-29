import { describe, expect, test } from "bun:test";
import type {
	ConversionRequest,
	ConvertedPoint,
	EcefPoint,
	EnuPoint,
	LlhPoint,
} from "@location-mcp/contracts";
import type { IConversionService } from "../../../src/services/conversion-service.ts";
import { ConversionService } from "../../../src/services/conversion-service.ts";

const ARC_SECOND: number = 1 / 3600;

function dms(degrees: number, minutes: number, seconds: number): number {
	return degrees + minutes / 60 + seconds * ARC_SECOND;
}

// EPSG Guidance Note 7-2 (IOGP publication 373-7-2), worked example of method 9602,
// geographic/geocentric conversions: a North Sea point on WGS 84.
const EPSG_9602_LLH: LlhPoint = {
	latitude: dms(53, 48, 33.82),
	longitude: dms(2, 7, 46.38),
	height: 73,
};
const EPSG_9602_ECEF: EcefPoint = {
	x: 3771793.968,
	y: 140253.342,
	z: 5124304.349,
};

const ORIGIN: LlhPoint = { latitude: 48.8584, longitude: 2.2945, height: 35 };

const service: IConversionService = new ConversionService();

function near(actual: number, expected: number, tolerance: number): void {
	expect(Math.abs(actual - expected)).toBeLessThanOrEqual(tolerance);
}

describe("ConversionService", () => {
	test("converts the EPSG 9602 example from LLH to ECEF within 1 mm", () => {
		const point: EcefPoint = service.convert({
			from: "llh",
			to: "ecef",
			point: EPSG_9602_LLH,
		}) as EcefPoint;
		near(point.x, EPSG_9602_ECEF.x, 1e-3);
		near(point.y, EPSG_9602_ECEF.y, 1e-3);
		near(point.z, EPSG_9602_ECEF.z, 1e-3);
	});

	test("converts the EPSG 9602 example from ECEF to LLH", () => {
		const point: LlhPoint = service.convert({
			from: "ecef",
			to: "llh",
			point: EPSG_9602_ECEF,
		}) as LlhPoint;
		near(point.latitude, EPSG_9602_LLH.latitude, 0.001 * ARC_SECOND);
		near(point.longitude, EPSG_9602_LLH.longitude, 0.001 * ARC_SECOND);
		near(point.height, EPSG_9602_LLH.height, 1e-3);
	});

	test("returns the point of a conversion within one frame as it is", () => {
		const llh: LlhPoint = { latitude: 90, longitude: 5, height: 0 };
		expect(service.convert({ from: "llh", to: "llh", point: llh })).toEqual(
			llh,
		);
		const enu: EnuPoint = { east: 1, north: 2, up: 3 };
		expect(
			service.convert({ from: "enu", to: "enu", point: enu, origin: ORIGIN }),
		).toEqual(enu);
	});

	test("puts the origin itself at the center of its tangent plane", () => {
		const point: EnuPoint = service.convert({
			from: "llh",
			to: "enu",
			point: ORIGIN,
			origin: ORIGIN,
		}) as EnuPoint;
		near(point.east, 0, 1e-6);
		near(point.north, 0, 1e-6);
		near(point.up, 0, 1e-6);
	});

	test("converts ENU to LLH and back around the origin", () => {
		const enu: EnuPoint = { east: 1200, north: -3400, up: 560 };
		const llh: ConvertedPoint = service.convert({
			from: "enu",
			to: "llh",
			point: enu,
			origin: ORIGIN,
		});
		const back: EnuPoint = service.convert({
			from: "llh",
			to: "enu",
			point: llh as LlhPoint,
			origin: ORIGIN,
		}) as EnuPoint;
		near(back.east, enu.east, 1e-6);
		near(back.north, enu.north, 1e-6);
		near(back.up, enu.up, 1e-6);
	});

	test("converts ENU to ECEF and back around the origin", () => {
		const ecef: EcefPoint = service.convert({
			from: "enu",
			to: "ecef",
			point: { east: 10, north: 20, up: 30 },
			origin: ORIGIN,
		}) as EcefPoint;
		const back: EnuPoint = service.convert({
			from: "ecef",
			to: "enu",
			point: ecef,
			origin: ORIGIN,
		}) as EnuPoint;
		near(back.east, 10, 1e-6);
		near(back.north, 20, 1e-6);
		near(back.up, 30, 1e-6);
	});

	test("ignores an origin where no frame is ENU", () => {
		const withOrigin: ConversionRequest = {
			from: "llh",
			to: "ecef",
			point: EPSG_9602_LLH,
			origin: ORIGIN,
		};
		expect(service.convert(withOrigin)).toEqual(
			service.convert({ from: "llh", to: "ecef", point: EPSG_9602_LLH }),
		);
	});

	test("refuses an ENU conversion without an origin, which the schema rules out", () => {
		expect(() =>
			service.convert({ from: "llh", to: "enu", point: ORIGIN }),
		).toThrow("origin");
	});
});
