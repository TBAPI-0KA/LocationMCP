import { describe, expect, test } from "bun:test";
import {
	conversionScene,
	fileScene,
	pointsScene,
} from "../../../src/scenes/conversions.ts";
import {
	pointsResourceFor,
	sceneBuilderFor,
} from "../../../src/scenes/index.ts";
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

	test("maps each conversion tool to its scene", () => {
		expect(sceneBuilderFor("convert_coordinates")).toBe(conversionScene);
		expect(sceneBuilderFor("convert_points")).toBe(pointsScene);
		expect(sceneBuilderFor("convert_file")).toBe(fileScene);
	});

	test("asks for the points resource of a batch tool's result without points only", () => {
		const content: Record<string, unknown> = {
			job: {
				id: "a",
				status: "completed",
				from: "llh",
				to: "ecef",
				total: 500,
			},
		};
		expect(pointsResourceFor("convert_file", content)).toBe(
			"location://jobs/a/result",
		);
		expect(pointsResourceFor("convert_points", content)).toBe(
			"location://jobs/a/result",
		);
		expect(
			pointsResourceFor("convert_points", { ...content, points: [] }),
		).toBe(undefined);
		expect(pointsResourceFor("convert_coordinates", content)).toBeUndefined();
	});

	test("has no scene for a tool the map does not draw", () => {
		expect(sceneBuilderFor("describe_place")).toBeUndefined();
	});
});
