import { Math as GeographicMath } from "geographiclib-geodesic";
import type { SinCos } from "./angles.ts";
import type { Ecef, Enu, Llh } from "./coordinates.ts";
import { ecefToLlh, llhToEcef } from "./ecef.ts";

/** The origin of a local tangent plane in ECEF, with its east, north and up unit vectors. */
interface TangentPlane {
	readonly origin: Ecef;
	readonly east: Ecef;
	readonly north: Ecef;
	readonly up: Ecef;
}

function tangentPlane(origin: Llh): TangentPlane {
	const { s: sphi, c: cphi }: SinCos = GeographicMath.sincosd(origin.latitude);
	const { s: slam, c: clam }: SinCos = GeographicMath.sincosd(origin.longitude);
	return {
		origin: llhToEcef(origin),
		east: { x: -slam, y: clam, z: 0 },
		north: { x: -sphi * clam, y: -sphi * slam, z: cphi },
		up: { x: cphi * clam, y: cphi * slam, z: sphi },
	};
}

function dot(a: Ecef, b: Ecef): number {
	return a.x * b.x + a.y * b.y + a.z * b.z;
}

/** Converts ECEF coordinates to ENU in the tangent plane of the origin, the origin's height included. */
export function ecefToEnu(point: Ecef, origin: Llh): Enu {
	const plane: TangentPlane = tangentPlane(origin);
	const offset: Ecef = {
		x: point.x - plane.origin.x,
		y: point.y - plane.origin.y,
		z: point.z - plane.origin.z,
	};
	return {
		east: dot(plane.east, offset),
		north: dot(plane.north, offset),
		up: dot(plane.up, offset),
	};
}

/** Converts ENU coordinates in the tangent plane of the origin to ECEF. */
export function enuToEcef(point: Enu, origin: Llh): Ecef {
	const {
		origin: center,
		east,
		north,
		up,
	}: TangentPlane = tangentPlane(origin);
	return {
		x: center.x + east.x * point.east + north.x * point.north + up.x * point.up,
		y: center.y + east.y * point.east + north.y * point.north + up.y * point.up,
		z: center.z + east.z * point.east + north.z * point.north + up.z * point.up,
	};
}

/** Converts geodetic coordinates to ENU in the tangent plane of the origin. */
export function llhToEnu(point: Llh, origin: Llh): Enu {
	return ecefToEnu(llhToEcef(point), origin);
}

/** Converts ENU coordinates in the tangent plane of the origin to geodetic ones. */
export function enuToLlh(point: Enu, origin: Llh): Llh {
	return ecefToLlh(enuToEcef(point, origin));
}
