import type { LatLng } from "./scene.ts";

// What the model is told of the shape the user selects on the map.

/** A position in a sentence, degrees to six decimals: `latitude 48.860600, longitude 2.337600`. */
export function positionText(point: LatLng): string {
	return `latitude ${point.latitude.toFixed(6)}, longitude ${point.longitude.toFixed(6)}`;
}

/** The selection of the shape that the subject names. */
export function selectionText(subject: string): string {
	return `Selected on the map: ${subject}.`;
}

/** The selection of a point, by its position. */
export function pointSelection(point: LatLng): string {
	return selectionText(`the point at ${positionText(point)}`);
}
