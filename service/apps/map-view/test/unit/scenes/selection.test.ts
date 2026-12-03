import { describe, expect, test } from "bun:test";
import {
	pointSelection,
	positionText,
	selectionText,
} from "../../../src/scenes/selection.ts";

describe("selection", () => {
	test("gives a position in degrees to six decimals", () => {
		expect(positionText({ latitude: 48.8606, longitude: -2.3376 })).toBe(
			"latitude 48.860600, longitude -2.337600",
		);
	});

	test("names the selected shape in one sentence", () => {
		expect(selectionText("the place Louvre")).toBe(
			"Selected on the map: the place Louvre.",
		);
		expect(pointSelection({ latitude: -17.7134, longitude: 179.9 })).toBe(
			"Selected on the map: the point at latitude -17.713400, longitude 179.900000.",
		);
	});
});
