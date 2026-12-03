import { geodesicInverse } from "@location-mcp/geodesy";
import type { LatLng } from "../scenes/scene.ts";

/** The largest radius that `find_nearby_places` takes, in meters. */
export const MAX_SEARCH_RADIUS: number = 21_000_000;

/**
 * A part of the map between two parallels and two meridians, in degrees. Its longitudes may lie
 * beyond ±180 where the map shows the other side of the antimeridian.
 */
export interface Bounds {
	readonly south: number;
	readonly west: number;
	readonly north: number;
	readonly east: number;
}

/**
 * The radius of a search around the center that reaches every corner of the bounds: the geodesic
 * distance to the farthest corner, rounded up to whole meters, and at most the tool's limit.
 */
export function searchRadius(center: LatLng, bounds: Bounds): number {
	const corners: LatLng[] = [
		{ latitude: bounds.south, longitude: bounds.west },
		{ latitude: bounds.south, longitude: bounds.east },
		{ latitude: bounds.north, longitude: bounds.west },
		{ latitude: bounds.north, longitude: bounds.east },
	];
	const farthest: number = Math.max(
		...corners.map(
			(corner: LatLng): number =>
				geodesicInverse({ ...center, height: 0 }, { ...corner, height: 0 })
					.distance,
		),
	);
	return Math.min(Math.ceil(farthest), MAX_SEARCH_RADIUS);
}

/** The center of a search at a point of the map: the point, its longitude brought by whole turns into [-180, 180), as the tools take it. */
export function searchCenter(point: LatLng): LatLng {
	return {
		latitude: point.latitude,
		longitude:
			point.longitude - 360 * Math.floor((point.longitude + 180) / 360),
	};
}
