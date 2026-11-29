import { describe, expect, test } from "bun:test";
import fc from "fast-check";
import {
	type DirectSolution,
	geodesicDirect,
	geodesicInverse,
	geodesicPolygon,
	type InverseSolution,
	type Llh,
	type PolygonMeasures,
	WGS84,
} from "../../src/index.ts";
import {
	anyLatitude,
	between,
	expectAngleNear,
	expectAzimuth,
	expectNear,
	expectRelativelyNear,
	latitude,
	llh,
	polygon,
} from "./support.ts";

type GeodTestLine = readonly [
	lat1: number,
	lon1: number,
	azi1: number,
	lat2: number,
	lon2: number,
	azi2: number,
	s12: number,
];

// Lines of Karney's geodesic test set GeodTest (https://doi.org/10.5281/zenodo.32156), their first
// seven fields, one from each of these categories: random, nearly antipodal, short, one end near
// a pole, both ends near opposite poles, nearly meridional, nearly equatorial.
const GEODTEST: readonly GeodTestLine[] = [
	[
		35.602540598169, 0, 111.870427868602, -19.406200172031696834,
		78.995799629955596127, 126.810557548058637274, 10299779.6328425,
	],
	[
		20.423135394589, 0, 169.895260694771, -21.179388017798691648,
		179.757116934570412271, 10.155770628519677379, 19917969.3423672,
	],
	[
		18.725775553796, 0, 98.927919777265, 18.724785210853172866,
		0.006615636046166963, 98.930043600815390181, 706.2676803,
	],
	[
		89.991989548145, 0, 90.383140967854, -61.038150741515986969,
		89.631261715462284382, 179.983444547483440057, 16771704.5214092,
	],
	[
		89.996344967961, 0, 118.710939348963, -89.996002848213014514,
		114.609255826886658305, 126.679770857297993955, 20003468.6532733,
	],
	[
		26.010745808687, 0, 0.001066006762, 64.958396828764391273,
		0.001576658648546905, 0.002258602266785352, 4328675.605565,
	],
	[
		0.003311913742, 0, 90.001862369144, 0.001762385472585824,
		32.846794581272844, 90.003358355630087731, 3656488.4472191,
	],
];

function at(latitude: number, longitude: number): Llh {
	return { latitude, longitude, height: 0 };
}

describe("geodesicInverse", () => {
	test("matches GeodTest within 1 mm and 1e-9°", () => {
		for (const [lat1, lon1, azi1, lat2, lon2, azi2, s12] of GEODTEST) {
			const solution: InverseSolution = geodesicInverse(
				at(lat1, lon1),
				at(lat2, lon2),
			);
			expectNear(solution.distance, s12, 1e-3);
			expectAngleNear(solution.initialAzimuth, azi1, 1e-9);
			expectAngleNear(solution.finalAzimuth, azi2, 1e-9);
		}
	});

	// Besides equal points, a pole under two longitudes and a parallel at ±180 are coincident.
	test("reports distance 0 and no azimuth for coincident points", () => {
		for (const [from, to] of [
			[at(-12.5, 72.25), at(-12.5, 72.25)],
			[at(90, 0), at(90, 45)],
			[at(-90, 10), at(-90, -120)],
			[at(40, 180), at(40, -180)],
		] as const) {
			expect(geodesicInverse(from, to)).toEqual({ distance: 0 });
		}
	});

	test("reports azimuths in [0, 360) unless the points coincide", () => {
		fc.assert(
			fc.property(
				llh(anyLatitude),
				llh(anyLatitude),
				(from: Llh, to: Llh): void => {
					const solution: InverseSolution = geodesicInverse(from, to);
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

describe("geodesicDirect", () => {
	test("matches GeodTest within 1e-9°", () => {
		for (const [lat1, lon1, azi1, lat2, lon2, azi2, s12] of GEODTEST) {
			const solution: DirectSolution = geodesicDirect(
				at(lat1, lon1),
				azi1,
				s12,
			);
			expectNear(solution.point.latitude, lat2, 1e-9);
			expectAngleNear(solution.point.longitude, lon2, 1e-9);
			expectAngleNear(solution.finalAzimuth, azi2, 1e-9);
		}
	});

	test("keeps the origin's height", () => {
		expect(
			geodesicDirect({ latitude: 10, longitude: 20, height: 120 }, 45, 1000)
				.point.height,
		).toBe(120);
	});

	test("is undone by the inverse within 1 mm and 1e-6°", () => {
		fc.assert(
			fc.property(
				llh(latitude),
				between(0, 360),
				between(1, 19_000_000),
				(origin: Llh, azimuth: number, distance: number): void => {
					const direct: DirectSolution = geodesicDirect(
						origin,
						azimuth,
						distance,
					);
					expectAzimuth(direct.finalAzimuth);
					const inverse: InverseSolution = geodesicInverse(
						origin,
						direct.point,
					);
					expectNear(inverse.distance, distance, 1e-3);
					expectAngleNear(inverse.initialAzimuth, azimuth, 1e-6);
				},
			),
		);
	});
});

describe("geodesicPolygon", () => {
	// The octant is one eighth of the ellipsoid, whose surface is 2πa² + π(b²/e) ln((1 + e)/(1 − e)).
	// Its perimeter is a quarter of the equator, πa/2, plus two meridian quadrants, each πA/2 with
	// the rectifying radius A = a/(1 + n) (1 + n²/4 + n⁴/64 + n⁶/256), n = f/(2 − f), whose
	// truncation stays below 1e-12 m.
	test("measures the octant", () => {
		const e: number = Math.sqrt(WGS84.e2);
		const surface: number =
			2 * Math.PI * WGS84.a ** 2 +
			((Math.PI * WGS84.b ** 2) / e) * Math.log((1 + e) / (1 - e));
		const n: number = WGS84.f / (2 - WGS84.f);
		const rectifyingRadius: number =
			(WGS84.a / (1 + n)) * (1 + n ** 2 / 4 + n ** 4 / 64 + n ** 6 / 256);
		const measures: PolygonMeasures = geodesicPolygon([
			at(0, 0),
			at(0, 90),
			at(90, 0),
		]);
		expectNear(measures.area, surface / 8, 1);
		expectNear(
			measures.perimeter,
			(Math.PI * WGS84.a) / 2 + Math.PI * rectifyingRadius,
			1e-3,
		);
	});

	test("does not depend on the order of the vertices", () => {
		fc.assert(
			fc.property(polygon, fc.nat(), (vertices: Llh[], shift: number): void => {
				const expected: PolygonMeasures = geodesicPolygon(vertices);
				const start: number = shift % vertices.length;
				for (const reordered of [
					vertices.toReversed(),
					[...vertices.slice(start), ...vertices.slice(0, start)],
				]) {
					const measures: PolygonMeasures = geodesicPolygon(reordered);
					expectRelativelyNear(measures.area, expected.area, 1e-9);
					expectRelativelyNear(measures.perimeter, expected.perimeter, 1e-9);
				}
			}),
		);
	});

	test("ignores the first vertex repeated at the end", () => {
		fc.assert(
			fc.property(polygon, (vertices: Llh[]): void => {
				const expected: PolygonMeasures = geodesicPolygon(vertices);
				const measures: PolygonMeasures = geodesicPolygon([
					...vertices,
					...vertices.slice(0, 1),
				]);
				expectRelativelyNear(measures.area, expected.area, 1e-9);
				expectRelativelyNear(measures.perimeter, expected.perimeter, 1e-9);
			}),
		);
	});
});
