import type { Ecef, Enu, Llh } from "@location-mcp/geodesy";
import { ecefToLlh, enuToLlh } from "@location-mcp/geodesy";
import type { LatLng } from "../scenes/scene.ts";

/** A point with the frame its coordinates are in. */
export type FramedPoint =
	| { readonly frame: "llh"; readonly point: Llh }
	| { readonly frame: "ecef"; readonly point: Ecef }
	| { readonly frame: "enu"; readonly point: Enu };

/** The point's geodetic position; undefined for an ENU point without an origin. */
export function positionOf(
	framed: FramedPoint,
	origin: Llh | undefined,
): LatLng | undefined {
	switch (framed.frame) {
		case "llh":
			return latLngOf(framed.point);
		case "ecef":
			return latLngOf(ecefToLlh(framed.point));
		case "enu":
			return origin === undefined
				? undefined
				: latLngOf(enuToLlh(framed.point, origin));
	}
}

function latLngOf(point: Llh): LatLng {
	return { latitude: point.latitude, longitude: point.longitude };
}
