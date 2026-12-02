import {
	geodesicDirect,
	geodesicInverse,
	type InverseSolution,
} from "@location-mcp/geodesy";
import type { LatLng } from "../scenes/scene.ts";

/** The longest stretch of a path between two drawn vertices, in meters. */
const MAX_SEGMENT: number = 100_000;

/**
 * The vertices of the geodesic from one point to another, at equal steps of at most 100 km and
 * at least one step, the last vertex being the end point itself. Longitudes are unwrapped: each
 * vertex's is the previous one's plus their difference brought into [-180, 180), so that a path
 * across the antimeridian is drawn the short way, and a path that continues another starts
 * from the other's unwrapped end.
 */
export function geodesicPath(from: LatLng, to: LatLng): LatLng[] {
	const start: LatLng = { ...from };
	const { distance, initialAzimuth }: InverseSolution = geodesicInverse(
		{ ...from, height: 0 },
		{ ...to, height: 0 },
	);
	const vertices: LatLng[] = [start];
	if (initialAzimuth !== undefined) {
		const segments: number = Math.max(1, Math.ceil(distance / MAX_SEGMENT));
		for (let step: number = 1; step < segments; step++) {
			const { latitude, longitude }: LatLng = geodesicDirect(
				{ ...from, height: 0 },
				initialAzimuth,
				(distance * step) / segments,
			).point;
			vertices.push(continued(vertices.at(-1) ?? start, latitude, longitude));
		}
	}
	vertices.push(continued(vertices.at(-1) ?? start, to.latitude, to.longitude));
	return vertices;
}

/**
 * The vertices of the geodesic that leaves the origin at the azimuth and runs for the distance, at
 * equal steps of at most 100 km and at least one step, longitudes unwrapped. Unlike `geodesicPath`
 * it follows the route traveled, which past the antipode is not the shortest one.
 */
export function geodesicTrack(
	origin: LatLng,
	azimuth: number,
	distance: number,
): LatLng[] {
	const start: LatLng = { ...origin };
	const vertices: LatLng[] = [start];
	const segments: number = Math.max(1, Math.ceil(distance / MAX_SEGMENT));
	for (let step: number = 1; step <= segments; step++) {
		const { latitude, longitude }: LatLng = geodesicDirect(
			{ ...origin, height: 0 },
			azimuth,
			(distance * step) / segments,
		).point;
		vertices.push(continued(vertices.at(-1) ?? start, latitude, longitude));
	}
	return vertices;
}

function continued(
	previous: LatLng,
	latitude: number,
	longitude: number,
): LatLng {
	const offset: number = longitude - previous.longitude;
	return {
		latitude,
		longitude:
			previous.longitude + offset - 360 * Math.floor((offset + 180) / 360),
	};
}
