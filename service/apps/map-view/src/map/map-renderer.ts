import type { McpUiStyles, McpUiTheme } from "@modelcontextprotocol/ext-apps";
import type { Bounds } from "../geometry/search.ts";
import type { LatLng, Scene, Shape } from "../scenes/scene.ts";

/** How the view looks: the host's theme and style variables, and the map's height. */
export interface Appearance {
	readonly theme: McpUiTheme;
	readonly styleVariables: McpUiStyles | undefined;
	/** In CSS pixels; undefined fills the container. */
	readonly height: number | undefined;
}

/** The controls the map offers besides zooming. */
export interface Controls {
	/** The display mode that the full-screen control requests; undefined hides the control. */
	readonly displayMode: "fullscreen" | "inline" | undefined;
	/** Whether the control that leads back to the first drawing shows. */
	readonly back: boolean;
	/** Whether "OpenStreetMap" in the attribution links to its copyright page. */
	readonly links: boolean;
}

/** What the map reports of the user's clicks. */
export interface MapListener {
	/** A click on the map outside the drawn shapes. */
	mapClicked(point: LatLng): void;
	/** A click on a drawn shape. */
	shapeClicked(shape: Shape): void;
	/** A click on the button of the popup that `offerSearch` opened at the point. */
	searchClicked(point: LatLng): void;
	/** A click on the control that leads back. */
	backClicked(): void;
	/** A click on the full-screen control. */
	fullScreenClicked(): void;
	/** A click on a link, which the map does not follow itself. */
	linkClicked(url: string): void;
}

/** Draws scenes on a map, and reports the user's clicks on it. */
export interface MapRenderer {
	/** Reports the user's clicks to the listener. */
	listen(listener: MapListener): void;
	/** Applies the appearance; what is drawn stays as it is. */
	applyAppearance(appearance: Appearance): void;
	/** Draws the scene in place of the previous one, shows its messages and fits the map to its shapes. */
	draw(scene: Scene): void;
	/** Shows the messages in place of the shown ones; the drawing and the map's view stay as they are. */
	showMessages(messages: readonly string[]): void;
	showControls(controls: Controls): void;
	/** Highlights a shape of the drawn scene, in place of the shape highlighted before. */
	select(shape: Shape): void;
	/** Opens a popup at the point with a button that asks for the places near it. */
	offerSearch(point: LatLng): void;
	/** The part of the map in view. */
	visibleBounds(): Bounds;
	/** Removes the map. */
	remove(): void;
}
