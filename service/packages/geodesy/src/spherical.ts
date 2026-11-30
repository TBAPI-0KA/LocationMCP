import { Math as GeographicMath } from "geographiclib-geodesic";
import { atan2d, type SinCos } from "./angles.ts";
import type { Llh } from "./coordinates.ts";
import { type InverseSolution, inverseSolution } from "./geodesic.ts";
import { WGS84 } from "./wgs84.ts";

/**
 * Solves the inverse problem on the sphere of mean radius R1: the haversine distance and the
 * great-circle azimuths; heights are ignored. Sines and cosines of degrees are exact at multiples
 * of 90°, so coincident points at a pole or across the antimeridian get distance 0 as well.
 */
export function sphericalInverse(from: Llh, to: Llh): InverseSolution {
	const { s: sphi1, c: cphi1 }: SinCos = GeographicMath.sincosd(from.latitude);
	const { s: sphi2, c: cphi2 }: SinCos = GeographicMath.sincosd(to.latitude);
	const lam12: number = to.longitude - from.longitude;
	const { s: slam12, c: clam12 }: SinCos = GeographicMath.sincosd(lam12);
	const halfPhi: number = GeographicMath.sincosd(
		(to.latitude - from.latitude) / 2,
	).s;
	const halfLam: number = GeographicMath.sincosd(lam12 / 2).s;
	// hav θ = hav Δφ + cos φ1 cos φ2 hav Δλ with hav x = sin²(x/2); rounding can carry it past 1
	// for antipodal points.
	const hav: number = Math.min(
		1,
		halfPhi * halfPhi + cphi1 * cphi2 * halfLam * halfLam,
	);
	return inverseSolution(
		2 * WGS84.meanRadius * Math.asin(Math.sqrt(hav)),
		atan2d(slam12 * cphi2, cphi1 * sphi2 - sphi1 * cphi2 * clam12),
		// The azimuth from the second point back to the first, turned by 180°.
		atan2d(slam12 * cphi1, sphi2 * cphi1 * clam12 - cphi2 * sphi1),
	);
}
