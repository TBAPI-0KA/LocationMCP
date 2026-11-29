import { Geodesic, type PolygonAreaClass } from "geographiclib-geodesic";
import { toAzimuth } from "./angles.ts";
import type { Llh } from "./coordinates.ts";

/**
 * The solution of an inverse problem: the distance in meters, and the azimuths at the first and
 * at the second point in [0, 360). Coincident points have none.
 */
export interface InverseSolution {
	readonly distance: number;
	readonly initialAzimuth?: number;
	readonly finalAzimuth?: number;
}

/** The solution of the direct problem: the destination and the azimuth there in [0, 360). */
export interface DirectSolution {
	readonly point: Llh;
	readonly finalAzimuth: number;
}

/** A polygon's area in square meters and perimeter in meters. */
export interface PolygonMeasures {
	readonly area: number;
	readonly perimeter: number;
}

// GeographicLib's typings leave every output optional because the output mask selects them; the
// standard mask, and an area polygon, return the members read here.
interface InverseOutput {
	readonly s12: number;
	readonly azi1: number;
	readonly azi2: number;
}

interface DirectOutput {
	readonly lat2: number;
	readonly lon2: number;
	readonly azi2: number;
}

interface PolygonOutput {
	readonly area: number;
	readonly perimeter: number;
}

/**
 * Builds an inverse solution from azimuths in [−180, 180]. A distance of exactly 0 means
 * coincident points, which have no azimuth.
 */
export function inverseSolution(
	distance: number,
	initialAzimuth: number,
	finalAzimuth: number,
): InverseSolution {
	return distance === 0
		? { distance }
		: {
				distance,
				initialAzimuth: toAzimuth(initialAzimuth),
				finalAzimuth: toAzimuth(finalAzimuth),
			};
}

/** Solves the inverse geodesic problem on the WGS 84 ellipsoid; heights are ignored. */
export function geodesicInverse(from: Llh, to: Llh): InverseSolution {
	const output: InverseOutput = Geodesic.WGS84.Inverse(
		from.latitude,
		from.longitude,
		to.latitude,
		to.longitude,
		Geodesic.STANDARD,
	) as InverseOutput;
	return inverseSolution(output.s12, output.azi1, output.azi2);
}

/**
 * Solves the direct geodesic problem on the WGS 84 ellipsoid: follows the geodesic from the
 * origin along the azimuth in degrees for the distance in meters. The destination keeps the
 * origin's height.
 */
export function geodesicDirect(
	origin: Llh,
	azimuth: number,
	distance: number,
): DirectSolution {
	const output: DirectOutput = Geodesic.WGS84.Direct(
		origin.latitude,
		origin.longitude,
		azimuth,
		distance,
		Geodesic.STANDARD,
	) as DirectOutput;
	return {
		point: {
			latitude: output.lat2,
			longitude: output.lon2,
			height: origin.height,
		},
		finalAzimuth: toAzimuth(output.azi2),
	};
}

/**
 * Measures the polygon whose edges are the geodesics between consecutive vertices, closed from
 * the last vertex to the first; heights are ignored and the order of the vertices does not matter.
 */
export function geodesicPolygon(vertices: readonly Llh[]): PolygonMeasures {
	const polygon: PolygonAreaClass = Geodesic.WGS84.Polygon(false);
	for (const vertex of vertices) {
		polygon.AddPoint(vertex.latitude, vertex.longitude);
	}
	// Signed, because the unsigned area of a clockwise polygon is the rest of the Earth.
	const { area, perimeter }: PolygonOutput = polygon.Compute(
		false,
		true,
	) as PolygonOutput;
	return { area: Math.abs(area), perimeter };
}
