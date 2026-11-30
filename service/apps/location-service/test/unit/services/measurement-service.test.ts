import { describe, expect, test } from "bun:test";
import type {
	AreaResult,
	DestinationResult,
	DistanceResult,
	LlhPoint,
} from "@location-mcp/contracts";
import { WGS84 } from "@location-mcp/geodesy";
import type { IMeasurementService } from "../../../src/services/measurement-service.ts";
import { MeasurementService } from "../../../src/services/measurement-service.ts";

const service: IMeasurementService = new MeasurementService();

function at(latitude: number, longitude: number, height: number = 0): LlhPoint {
	return { latitude, longitude, height };
}

function near(
	actual: number | undefined,
	expected: number,
	tolerance: number,
): void {
	expect(actual).toBeDefined();
	expect(Math.abs((actual ?? Number.NaN) - expected)).toBeLessThanOrEqual(
		tolerance,
	);
}

/** Compares angles in degrees modulo 360. */
function angleNear(
	actual: number | undefined,
	expected: number,
	tolerance: number,
): void {
	expect(actual).toBeDefined();
	const difference: number =
		((((actual ?? Number.NaN) - expected) % 360) + 540) % 360;
	expect(Math.abs(difference - 180)).toBeLessThanOrEqual(tolerance);
}

interface GeodTestLine {
	lat1: number;
	lon1: number;
	azi1: number;
	lat2: number;
	lon2: number;
	azi2: number;
	s12: number;
}

// Lines of Karney's geodesic test set GeodTest (https://doi.org/10.5281/zenodo.32156): a random
// one and a short one.
const GEODTEST: readonly GeodTestLine[] = [
	{
		lat1: 35.602540598169,
		lon1: 0,
		azi1: 111.870427868602,
		lat2: -19.406200172031696834,
		lon2: 78.995799629955596127,
		azi2: 126.810557548058637274,
		s12: 10299779.6328425,
	},
	{
		lat1: 18.725775553796,
		lon1: 0,
		azi1: 98.927919777265,
		lat2: 18.724785210853172866,
		lon2: 0.006615636046166963,
		azi2: 98.930043600815390181,
		s12: 706.2676803,
	},
];

describe("distance", () => {
	test("matches GeodTest within 1 mm and 1e-9 degrees", () => {
		for (const line of GEODTEST) {
			const result: DistanceResult = service.distance({
				from: at(line.lat1, line.lon1),
				to: at(line.lat2, line.lon2),
				method: "geodesic",
			});
			expect(result.method).toBe("geodesic");
			near(result.distance, line.s12, 1e-3);
			angleNear(result.initialAzimuth, line.azi1, 1e-9);
			angleNear(result.finalAzimuth, line.azi2, 1e-9);
		}
	});

	test("measures a quarter of the mean sphere's circumference by haversine", () => {
		const result: DistanceResult = service.distance({
			from: at(0, 0),
			to: at(0, 90),
			method: "haversine",
		});
		expect(result.method).toBe("haversine");
		near(result.distance, (Math.PI * WGS84.meanRadius) / 2, 1e-3);
		angleNear(result.initialAzimuth, 90, 1e-9);
		angleNear(result.finalAzimuth, 90, 1e-9);
	});

	test("measures the chord between ECEF points, heights included", () => {
		const result: DistanceResult = service.distance({
			from: at(48.8584, 2.2945, 0),
			to: at(48.8584, 2.2945, 250),
			method: "chord",
		});
		expect(result.method).toBe("chord");
		near(result.distance, 250, 1e-6);
	});

	test("reports no azimuth for a chord", () => {
		const result: DistanceResult = service.distance({
			from: at(0, 0),
			to: at(0, 1),
			method: "chord",
		});
		expect(result).not.toHaveProperty("initialAzimuth");
		expect(result).not.toHaveProperty("finalAzimuth");
	});

	test("reports distance 0 and no azimuth for coincident points", () => {
		for (const method of ["geodesic", "haversine", "chord"] as const) {
			expect(
				service.distance({ from: at(10, 20), to: at(10, 20), method }),
			).toEqual({ distance: 0, method });
		}
	});

	test("ignores heights for the geodesic and haversine methods", () => {
		for (const method of ["geodesic", "haversine"] as const) {
			expect(
				service.distance({ from: at(1, 2, 5000), to: at(3, 4, -100), method }),
			).toEqual(service.distance({ from: at(1, 2), to: at(3, 4), method }));
		}
	});
});

describe("destination", () => {
	test("matches GeodTest within 1e-9 degrees", () => {
		for (const line of GEODTEST) {
			const result: DestinationResult = service.destination({
				origin: at(line.lat1, line.lon1),
				azimuth: line.azi1,
				distance: line.s12,
			});
			near(result.point.latitude, line.lat2, 1e-9);
			angleNear(result.point.longitude, line.lon2, 1e-9);
			angleNear(result.finalAzimuth, line.azi2, 1e-9);
		}
	});

	test("stays at the origin for distance 0, with the azimuth unchanged", () => {
		const result: DestinationResult = service.destination({
			origin: at(35.5, 139.7),
			azimuth: 72.5,
			distance: 0,
		});
		near(result.point.latitude, 35.5, 1e-9);
		near(result.point.longitude, 139.7, 1e-9);
		near(result.finalAzimuth, 72.5, 1e-9);
	});

	test("keeps the origin's height", () => {
		expect(
			service.destination({
				origin: at(10, 20, 120),
				azimuth: 45,
				distance: 1000,
			}).point.height,
		).toBe(120);
	});

	test("reports the final azimuth in [0, 360)", () => {
		const result: DestinationResult = service.destination({
			origin: at(0, 0),
			azimuth: 270,
			distance: 1000,
		});
		near(result.finalAzimuth, 270, 1e-9);
	});
});

describe("area", () => {
	// The surface of an oblate ellipsoid: 2πa² (1 + (1 − e²)/e · atanh e).
	const e: number = Math.sqrt(WGS84.e2);
	const surface: number =
		2 * Math.PI * WGS84.a ** 2 * (1 + ((1 - WGS84.e2) / e) * Math.atanh(e));

	test("measures an octant as an eighth of the ellipsoid's surface", () => {
		const result: AreaResult = service.area({
			vertices: [at(0, 0), at(0, 90), at(90, 0)],
		});
		near(result.area, surface / 8, 1);
	});

	test("gives the same area and perimeter for reversed vertices", () => {
		const vertices: LlhPoint[] = [at(0, 0), at(0, 90), at(90, 0)];
		const forward: AreaResult = service.area({ vertices });
		const reversed: AreaResult = service.area({
			vertices: [...vertices].reverse(),
		});
		near(reversed.area / forward.area, 1, 1e-9);
		near(reversed.perimeter / forward.perimeter, 1, 1e-9);
	});
});
