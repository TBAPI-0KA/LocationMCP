import type { McpUiStyles, McpUiTheme } from "@modelcontextprotocol/ext-apps";
import type { Scene } from "../scenes/scene.ts";

/** How the view looks: the host's theme and style variables, and the map's height. */
export interface Appearance {
	readonly theme: McpUiTheme;
	readonly styleVariables: McpUiStyles | undefined;
	/** In CSS pixels; undefined fills the container. */
	readonly height: number | undefined;
}

/** Draws scenes on a map. */
export interface MapRenderer {
	/** Applies the appearance; what is drawn stays as it is. */
	applyAppearance(appearance: Appearance): void;
	/** Draws the scene in place of the previous one, shows its messages and fits the map to its shapes. */
	draw(scene: Scene): void;
	/** Removes the map. */
	remove(): void;
}
