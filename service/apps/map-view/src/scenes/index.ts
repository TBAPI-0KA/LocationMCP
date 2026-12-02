import { areaScene, destinationScene, distanceScene } from "./measurements.ts";
import {
	deletionScene,
	nearbyPlacesScene,
	placePageScene,
	placeScene,
} from "./places.ts";
import type { SceneBuilder } from "./scene.ts";

const BUILDERS: ReadonlyMap<string, SceneBuilder> = new Map<
	string,
	SceneBuilder
>([
	["list_places", placePageScene],
	["find_nearby_places", nearbyPlacesScene],
	["create_place", placeScene],
	["update_place", placeScene],
	["delete_place", deletionScene],
	["measure_distance", distanceScene],
	["find_destination", destinationScene],
	["measure_area", areaScene],
]);

/** The scene builder for a tool's calls; undefined for a tool the map does not draw. */
export function sceneBuilderFor(toolName: string): SceneBuilder | undefined {
	return BUILDERS.get(toolName);
}
