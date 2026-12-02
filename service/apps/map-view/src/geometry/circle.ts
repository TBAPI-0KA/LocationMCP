import { geodesicDirect, type Llh } from "@location-mcp/geodesy";
import type { LatLng } from "../scenes/scene.ts";

/** Degrees of azimuth between consecutive vertices of a geodesic circle: 72 vertices. */
const AZIMUTH_STEP: number = 5;

/**
 * The vertices of a geodesic circle: the points that the geodesics from the center reach at the
 * radius in meters, every 5 degrees of azimuth clockwise from north. Their longitudes stay within
 * 180 degrees of the center's, so that a circle across the antimeridian is drawn in one piece.
 */
export function geodesicCircle(center: LatLng, radius: number): LatLng[] {
	const origin: Llh = {
		latitude: center.latitude,
		longitude: center.longitude,
		height: 0,
	};
	const vertices: LatLng[] = [];
	for (let azimuth: number = 0; azimuth < 360; azimuth += AZIMUTH_STEP) {
		const { latitude, longitude }: Llh = geodesicDirect(
			origin,
			azimuth,
			radius,
		).point;
		const offset: number = longitude - center.longitude;
		vertices.push({
			latitude,
			longitude: center.longitude + offset - 360 * Math.round(offset / 360),
		});
	}
	return vertices;
}
