import { describe, expect, test } from "bun:test";
import type {
	NearbyPlaceList,
	Place,
	PlaceList,
} from "@location-mcp/contracts";
import {
	deletionScene,
	MORE_PLACES,
	NO_PLACES,
	nearbyPlacesScene,
	placePageScene,
	placeScene,
} from "../../../src/scenes/places.ts";
import type { Marker, Scene } from "../../../src/scenes/scene.ts";

const EIFFEL_TOWER: Place = {
	id: "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90",
	name: "Eiffel Tower",
	description: "Wrought-iron lattice tower",
	latitude: 48.8583701,
	longitude: 2.2944813,
	height: 330,
	tags: ["landmark", "paris"],
	createdAt: "2026-03-14T09:26:53.589Z",
	updatedAt: "2026-03-14T09:26:53.589Z",
};

const LOUVRE: Place = {
	id: "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91",
	name: "Louvre",
	latitude: 48.8606,
	longitude: 2.3376,
	height: 35.25,
	tags: [],
	createdAt: "2026-03-14T09:27:00.000Z",
	updatedAt: "2026-03-14T09:27:00.000Z",
};

const SEARCH: Readonly<Record<string, unknown>> = {
	latitude: 48.8566,
	longitude: 2.3522,
	radius: 5000,
	limit: 50,
};

function names(scene: Scene | undefined): (string | undefined)[] {
	return (scene?.markers ?? []).map((marker: Marker): string | undefined =>
		marker.kind === "point" ? undefined : marker.label,
	);
}

describe("list_places", () => {
	test("draws a labeled marker per place, with its popup", () => {
		const page: PlaceList = { items: [EIFFEL_TOWER, LOUVRE] };
		const scene: Scene | undefined = placePageScene({}, page);
		expect(names(scene)).toEqual(["Eiffel Tower", "Louvre"]);
		expect(scene?.messages).toEqual([]);
		expect(scene?.markers[0]).toEqual({
			kind: "place",
			position: { latitude: 48.8583701, longitude: 2.2944813 },
			label: "Eiffel Tower",
			popup: {
				title: "Eiffel Tower",
				lines: [
					{ label: "Latitude", value: "48.858370°" },
					{ label: "Longitude", value: "2.294481°" },
					{ label: "Height", value: "330 m" },
					{ label: "Description", value: "Wrought-iron lattice tower" },
					{ label: "Tags", value: "landmark, paris" },
				],
			},
			selection:
				"Selected on the map: the place Eiffel Tower (id 0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90), latitude 48.858370, longitude 2.294481.",
		});
		expect(scene?.markers[1]?.popup?.lines).toEqual([
			{ label: "Latitude", value: "48.860600°" },
			{ label: "Longitude", value: "2.337600°" },
			{ label: "Height", value: "35.25 m" },
		]);
	});

	test("notes that more places follow when the page has a next cursor", () => {
		const page: PlaceList = { items: [EIFFEL_TOWER], nextCursor: "b3BhcXVl" };
		const scene: Scene | undefined = placePageScene({}, page);
		expect(names(scene)).toEqual(["Eiffel Tower"]);
		expect(scene?.messages).toEqual([MORE_PLACES]);
	});

	test("reads a null cursor and a null description as absent", () => {
		const scene: Scene | undefined = placePageScene(
			{},
			{ items: [{ ...LOUVRE, description: null }], nextCursor: null },
		);
		expect(scene?.messages).toEqual([]);
		expect(scene?.markers[0]?.popup?.lines).toHaveLength(3);
	});

	test("draws nothing for an empty page and says so", () => {
		const scene: Scene | undefined = placePageScene({}, { items: [] });
		expect(scene).toEqual({
			markers: [],
			paths: [],
			areas: [],
			messages: [NO_PLACES],
		});
	});

	test("cannot draw a place without its coordinates or its id", () => {
		expect(
			placePageScene({}, { items: [{ ...LOUVRE, latitude: undefined }] }),
		).toBeUndefined();
		expect(
			placePageScene({}, { items: [{ ...LOUVRE, id: undefined }] }),
		).toBeUndefined();
		expect(placePageScene({}, undefined)).toBeUndefined();
	});
});

describe("find_nearby_places", () => {
	const found: NearbyPlaceList = {
		items: [
			{ place: LOUVRE, distance: 1234.5678 },
			{ place: EIFFEL_TOWER, distance: 523.4567 },
		],
	};

	test("draws the search point, its area and the places with their distances", () => {
		const scene: Scene | undefined = nearbyPlacesScene(SEARCH, found);
		expect(scene?.markers[0]).toEqual({
			kind: "point",
			position: { latitude: 48.8566, longitude: 2.3522 },
			popup: {
				title: "Search point",
				lines: [
					{ label: "Latitude", value: "48.856600°" },
					{ label: "Longitude", value: "2.352200°" },
					{ label: "Radius", value: "5.000 km" },
				],
			},
			selection:
				"Selected on the map: the point at latitude 48.856600, longitude 2.352200.",
		});
		expect(names(scene)).toEqual([undefined, "Louvre", "Eiffel Tower"]);
		expect(scene?.markers[1]?.selection).toBe(
			"Selected on the map: the place Louvre (id 0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91), latitude 48.860600, longitude 2.337600.",
		);
		expect(scene?.markers[1]?.popup?.lines[0]).toEqual({
			label: "Distance",
			value: "1.235 km",
		});
		expect(scene?.markers[2]?.popup?.lines[0]).toEqual({
			label: "Distance",
			value: "523.457 m",
		});
		expect(scene?.areas).toHaveLength(1);
		expect(scene?.areas[0]?.boundary).toHaveLength(72);
		expect(scene?.areas[0]?.popup).toBeUndefined();
		expect(scene?.areas[0]?.selection).toBeUndefined();
		expect(scene?.messages).toEqual([]);
	});

	test("draws the search area alone when no place is found, and says so", () => {
		const scene: Scene | undefined = nearbyPlacesScene(SEARCH, { items: [] });
		expect(scene?.markers.map((marker: Marker): string => marker.kind)).toEqual(
			["point"],
		);
		expect(scene?.areas).toHaveLength(1);
		expect(scene?.messages).toEqual([NO_PLACES]);
	});

	test("cannot draw without the search arguments or the distances", () => {
		expect(nearbyPlacesScene({}, found)).toBeUndefined();
		expect(
			nearbyPlacesScene(SEARCH, { items: [{ place: LOUVRE }] }),
		).toBeUndefined();
	});
});

describe("create_place and update_place", () => {
	test("draws the place", () => {
		expect(names(placeScene({ name: "Louvre" }, LOUVRE))).toEqual(["Louvre"]);
		expect(placeScene({}, { ...LOUVRE, height: undefined })).toBeUndefined();
	});
});

describe("delete_place", () => {
	test("marks a deleted place as deleted", () => {
		const scene: Scene | undefined = deletionScene(
			{ id: LOUVRE.id },
			{ deleted: true, place: LOUVRE },
		);
		expect(scene?.markers).toHaveLength(1);
		expect(scene?.markers[0]?.kind).toBe("deleted-place");
		expect(scene?.markers[0]?.label).toBe("Louvre (deleted)");
		expect(scene?.markers[0]?.popup?.title).toBe("Louvre (deleted)");
		expect(scene?.markers[0]?.selection).toBe(
			"Selected on the map: the deleted place Louvre (id 0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91), latitude 48.860600, longitude 2.337600.",
		);
	});

	test("draws a place that was not deleted as it is", () => {
		const scene: Scene | undefined = deletionScene(
			{ id: LOUVRE.id },
			{ deleted: false, place: LOUVRE },
		);
		expect(scene?.markers[0]?.kind).toBe("place");
		expect(scene?.markers[0]?.label).toBe("Louvre");
	});

	test("cannot draw without knowing whether the place was deleted", () => {
		expect(deletionScene({}, { place: LOUVRE })).toBeUndefined();
	});
});
