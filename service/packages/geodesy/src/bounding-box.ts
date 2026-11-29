import { Math as GeographicMath } from "geographiclib-geodesic";
import { DEGREE } from "./angles.ts";
import type { Llh } from "./coordinates.ts";
import { WGS84 } from "./wgs84.ts";

/** A closed range of angles in degrees, `min` ≤ `max`. */
export interface DegreeRange {
	readonly min: number;
	readonly max: number;
}

/**
 * A latitude range and one longitude range, or two where the box crosses the antimeridian: one
 * ending at 180 and one starting at −180.
 */
export interface BoundingBox {
	readonly latitudes: DegreeRange;
	readonly longitudes:
		| readonly [DegreeRange]
		| readonly [DegreeRange, DegreeRange];
}

/** The smallest meridional radius of curvature, at the equator. */
const MIN_MERIDIONAL_RADIUS: number = WGS84.b ** 2 / WGS84.a;

/**
 * Widens each half-extent by about 0.1 mm. Where a bound is tight, on the equator northwards or
 * eastwards, the rounding of the bound and of the coordinates compared with it could otherwise
 * exclude a point at the full radius.
 */
const MARGIN: number = 1e-9;

const ALL_LONGITUDES: readonly [DegreeRange] = [{ min: -180, max: 180 }];

/**
 * A box containing every point within the geodesic distance `radius` in meters of the center;
 * heights are ignored. Along any path, latitude changes by at most the distance over the smallest
 * meridional radius of curvature, b²/a, and longitude by at most the distance over a·cos φmax,
 * φmax being the largest absolute latitude of that band: no parallel within it is shorter. The
 * longitudes cover [−180, 180] when the band reaches a pole or the half-width reaches 180°.
 */
export function boundingBox(center: Llh, radius: number): BoundingBox {
	const halfHeight: number = radius / MIN_MERIDIONAL_RADIUS / DEGREE + MARGIN;
	const south: number = center.latitude - halfHeight;
	const north: number = center.latitude + halfHeight;
	const latitudes: DegreeRange = {
		min: Math.max(south, -90),
		max: Math.min(north, 90),
	};
	if (south <= -90 || north >= 90) {
		return { latitudes, longitudes: ALL_LONGITUDES };
	}
	const maxLatitude: number = Math.max(Math.abs(south), Math.abs(north));
	const halfWidth: number =
		radius / (WGS84.a * GeographicMath.sincosd(maxLatitude).c) / DEGREE +
		MARGIN;
	if (halfWidth >= 180) {
		return { latitudes, longitudes: ALL_LONGITUDES };
	}
	const west: number = center.longitude - halfWidth;
	const east: number = center.longitude + halfWidth;
	if (west < -180) {
		return {
			latitudes,
			longitudes: [
				{ min: west + 360, max: 180 },
				{ min: -180, max: east },
			],
		};
	}
	if (east > 180) {
		return {
			latitudes,
			longitudes: [
				{ min: west, max: 180 },
				{ min: -180, max: east - 360 },
			],
		};
	}
	return { latitudes, longitudes: [{ min: west, max: east }] };
}
