import type { Area, LatLng, Marker, Path, Scene } from "./scene.ts";

/**
 * The scene with every shape moved by whole turns of longitude into the narrowest band of 360
 * degrees that holds all of them, so that shapes on both sides of the antimeridian are drawn next
 * to each other and the map fits them rather than the whole world. A path or an area moves as a
 * whole, keeping the continuous longitudes its builder gave it. Popups keep the true coordinates.
 */
export function alignLongitudes(scene: Scene): Scene {
	const longitudes: number[] = [
		...scene.markers.map((marker: Marker): number => marker.position.longitude),
		...scene.paths.flatMap((path: Path): number[] =>
			path.points.map(longitudeOf),
		),
		...scene.areas.flatMap((area: Area): number[] =>
			area.boundary.map(longitudeOf),
		),
	];
	if (longitudes.length === 0) {
		return scene;
	}
	const west: number = westEdge(longitudes);
	return {
		...scene,
		markers: scene.markers.map(
			(marker: Marker): Marker => ({
				...marker,
				position: shifted(marker.position, turnsInto(marker.position, west)),
			}),
		),
		paths: scene.paths.map(
			(path: Path): Path => ({ ...path, points: moved(path.points, west) }),
		),
		areas: scene.areas.map(
			(area: Area): Area => ({ ...area, boundary: moved(area.boundary, west) }),
		),
	};
}

function longitudeOf(point: LatLng): number {
	return point.longitude;
}

/** The western edge of the narrowest band holding the longitudes: the end of the widest gap between them. */
function westEdge(longitudes: readonly number[]): number {
	const sorted: number[] = longitudes
		.map(
			(longitude: number): number =>
				longitude - 360 * Math.floor((longitude + 180) / 360),
		)
		.sort((a: number, b: number): number => a - b);
	let west: number = sorted[0] ?? 0;
	let widestGap: number = (sorted[0] ?? 0) + 360 - (sorted.at(-1) ?? 0);
	for (let index: number = 1; index < sorted.length; index++) {
		const gap: number = (sorted[index] ?? 0) - (sorted[index - 1] ?? 0);
		if (gap > widestGap) {
			widestGap = gap;
			west = sorted[index] ?? 0;
		}
	}
	return west;
}

/** The whole turns to add to a point's longitude to bring it into [west, west + 360). */
function turnsInto(point: LatLng, west: number): number {
	return -Math.floor((point.longitude - west) / 360);
}

function shifted(point: LatLng, turns: number): LatLng {
	return turns === 0
		? point
		: { latitude: point.latitude, longitude: point.longitude + 360 * turns };
}

/** The points of a path or an area, moved as a whole by the turns that bring the first one into the band. */
function moved(points: readonly LatLng[], west: number): LatLng[] {
	const first: LatLng | undefined = points[0];
	const turns: number = first === undefined ? 0 : turnsInto(first, west);
	return points.map((point: LatLng): LatLng => shifted(point, turns));
}
