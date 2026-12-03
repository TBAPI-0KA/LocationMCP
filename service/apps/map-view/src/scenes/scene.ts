/** A point on the WGS 84 ellipsoid: geodetic latitude and longitude in degrees. */
export interface LatLng {
	readonly latitude: number;
	readonly longitude: number;
}

/** A line of a popup: what it gives, and its value. */
export interface PopupLine {
	readonly label: string;
	readonly value: string;
}

/** A shape's popup: a title and lines, all plain text. */
export interface Popup {
	readonly title: string;
	readonly lines: readonly PopupLine[];
}

/** What a marker stands for; the renderer gives each kind its look. */
export type MarkerKind = "place" | "deleted-place" | "point" | "origin";

export interface Marker {
	readonly kind: MarkerKind;
	readonly position: LatLng;
	/** Shown next to the marker. */
	readonly label?: string;
	readonly popup?: Popup;
	/** What the model is told when the user selects the marker. */
	readonly selection?: string;
}

/** A line through its points, in order. */
export interface Path {
	readonly points: readonly LatLng[];
	readonly label?: string;
	readonly popup?: Popup;
	readonly selection?: string;
}

/** An area within its boundary, the last point joined to the first. */
export interface Area {
	readonly boundary: readonly LatLng[];
	readonly label?: string;
	readonly popup?: Popup;
	readonly selection?: string;
}

/** A shape of a scene, which the user can select. */
export type Shape = Marker | Path | Area;

/** What the map draws for a call: its shapes, and messages about them. */
export interface Scene {
	readonly markers: readonly Marker[];
	readonly paths: readonly Path[];
	readonly areas: readonly Area[];
	readonly messages: readonly string[];
}

/** Builds the scene of a call from its arguments and its result's structured content; undefined when the content lacks what the scene needs. */
export type SceneBuilder = (
	args: Readonly<Record<string, unknown>>,
	content: unknown,
) => Scene | undefined;

/** A scene that draws nothing and says why. */
export function messageScene(message: string): Scene {
	return { markers: [], paths: [], areas: [], messages: [message] };
}
