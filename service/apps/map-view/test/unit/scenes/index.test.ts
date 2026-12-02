import { describe, expect, test } from "bun:test";
import { sceneBuilderFor } from "../../../src/scenes/index.ts";
import {
	areaScene,
	destinationScene,
	distanceScene,
} from "../../../src/scenes/measurements.ts";
import {
	deletionScene,
	nearbyPlacesScene,
	placePageScene,
	placeScene,
} from "../../../src/scenes/places.ts";

describe("sceneBuilderFor", () => {
	test("maps each place tool to its scene", () => {
		expect(sceneBuilderFor("list_places")).toBe(placePageScene);
		expect(sceneBuilderFor("find_nearby_places")).toBe(nearbyPlacesScene);
		expect(sceneBuilderFor("create_place")).toBe(placeScene);
		expect(sceneBuilderFor("update_place")).toBe(placeScene);
		expect(sceneBuilderFor("delete_place")).toBe(deletionScene);
	});

	test("maps each measurement tool to its scene", () => {
		expect(sceneBuilderFor("measure_distance")).toBe(distanceScene);
		expect(sceneBuilderFor("find_destination")).toBe(destinationScene);
		expect(sceneBuilderFor("measure_area")).toBe(areaScene);
	});

	test("has no scene for a tool the map does not draw", () => {
		expect(sceneBuilderFor("describe_place")).toBeUndefined();
		expect(sceneBuilderFor("convert_points")).toBeUndefined();
	});
});
