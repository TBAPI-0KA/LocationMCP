import {
	conversionScene,
	fileScene,
	missingPointsResource,
	pointsScene,
} from "./conversions.ts";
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
	["convert_coordinates", conversionScene],
	["convert_points", pointsScene],
	["convert_file", fileScene],
]);

/** The scene builder for a tool's calls; undefined for a tool the map does not draw. */
export function sceneBuilderFor(toolName: string): SceneBuilder | undefined {
	return BUILDERS.get(toolName);
}

/** The batch tools, whose results may leave their points to a resource. */
const BATCH_TOOLS: ReadonlySet<string> = new Set<string>([
	"convert_points",
	"convert_file",
]);

/** The resource that holds the points of a batch result that does not carry them; undefined for any other call. */
export function pointsResourceFor(
	toolName: string,
	content: unknown,
): string | undefined {
	return BATCH_TOOLS.has(toolName) ? missingPointsResource(content) : undefined;
}
