import type {
	NearbyPlace,
	NearbyQuery,
	Place,
	PlaceList,
} from "@location-mcp/contracts";
import { z } from "zod";
import { geodesicCircle } from "../geometry/circle.ts";
import { formatDegrees, formatDistance, formatMeters } from "./format.ts";
import type {
	Area,
	LatLng,
	Marker,
	MarkerKind,
	PopupLine,
	Scene,
} from "./scene.ts";
import { pointSelection, positionText, selectionText } from "./selection.ts";

/** The members of a place that the map shows or tells the model. */
type ShownPlace = Pick<
	Place,
	"id" | "name" | "description" | "latitude" | "longitude" | "height" | "tags"
>;

interface ShownPage extends Pick<PlaceList, "nextCursor"> {
	items: ShownPlace[];
}

interface ShownNearbyPlace extends Pick<NearbyPlace, "distance"> {
	place: ShownPlace;
}

interface ShownNearbyList {
	items: ShownNearbyPlace[];
}

/** What `delete_place` answers: whether the place was deleted, and the place. */
interface ShownDeletion {
	deleted: boolean;
	place: ShownPlace;
}

type Search = Pick<NearbyQuery, "latitude" | "longitude" | "radius">;

/** Null, which the tools' output schemas allow, reads as an absent member. */
const absentWhenNull: z.ZodType<string | undefined> = z
	.string()
	.nullish()
	.transform((value: string | null | undefined): string | undefined =>
		value === null ? undefined : value,
	);

const placeSchema: z.ZodType<ShownPlace> = z.object({
	id: z.string(),
	name: z.string(),
	description: absentWhenNull,
	latitude: z.number(),
	longitude: z.number(),
	height: z.number(),
	tags: z.array(z.string()),
});

const pageSchema: z.ZodType<ShownPage> = z.object({
	items: z.array(placeSchema),
	nextCursor: absentWhenNull,
});

const nearbyListSchema: z.ZodType<ShownNearbyList> = z.object({
	items: z.array(z.object({ place: placeSchema, distance: z.number() })),
});

const deletionSchema: z.ZodType<ShownDeletion> = z.object({
	deleted: z.boolean(),
	place: placeSchema,
});

const searchSchema: z.ZodType<Search> = z.object({
	latitude: z.number(),
	longitude: z.number(),
	radius: z.number(),
});

export const NO_PLACES: string = "No places were found.";
export const MORE_PLACES: string =
	"More places follow; the map shows this page.";

/** `list_places`: a marker per place of the page, and a note when more places follow. */
export function placePageScene(
	_args: Readonly<Record<string, unknown>>,
	content: unknown,
): Scene | undefined {
	const page: z.ZodSafeParseResult<ShownPage> = pageSchema.safeParse(content);
	if (!page.success) {
		return undefined;
	}
	const messages: string[] = [];
	if (page.data.items.length === 0) {
		messages.push(NO_PLACES);
	}
	if (page.data.nextCursor !== undefined) {
		messages.push(MORE_PLACES);
	}
	return scene(
		page.data.items.map((place: ShownPlace): Marker => placeMarker(place)),
		[],
		messages,
	);
}

/** `find_nearby_places`: the search point and radius from the arguments, and a marker per place found. */
export function nearbyPlacesScene(
	args: Readonly<Record<string, unknown>>,
	content: unknown,
): Scene | undefined {
	const search: z.ZodSafeParseResult<Search> = searchSchema.safeParse(args);
	const found: z.ZodSafeParseResult<ShownNearbyList> =
		nearbyListSchema.safeParse(content);
	if (!search.success || !found.success) {
		return undefined;
	}
	const { latitude, longitude, radius }: Search = search.data;
	const center: LatLng = { latitude, longitude };
	const radiusLine: PopupLine = {
		label: "Radius",
		value: formatDistance(radius),
	};
	const searchPoint: Marker = {
		kind: "point",
		position: center,
		popup: {
			title: "Search point",
			lines: [...coordinateLines(center), radiusLine],
		},
		selection: pointSelection(center),
	};
	// Neither a popup nor a selection, so that a click inside it reaches the map: the search point's popup gives the radius.
	const searchArea: Area = { boundary: geodesicCircle(center, radius) };
	return scene(
		[
			searchPoint,
			...found.data.items.map(
				({ place, distance }: ShownNearbyPlace): Marker =>
					placeMarker(place, "place", [
						{ label: "Distance", value: formatDistance(distance) },
					]),
			),
		],
		[searchArea],
		found.data.items.length === 0 ? [NO_PLACES] : [],
	);
}

/** `create_place` and `update_place`: the place. */
export function placeScene(
	_args: Readonly<Record<string, unknown>>,
	content: unknown,
): Scene | undefined {
	const place: z.ZodSafeParseResult<ShownPlace> =
		placeSchema.safeParse(content);
	return place.success ? scene([placeMarker(place.data)]) : undefined;
}

/** `delete_place`: the place, marked as deleted when it was. */
export function deletionScene(
	_args: Readonly<Record<string, unknown>>,
	content: unknown,
): Scene | undefined {
	const deletion: z.ZodSafeParseResult<ShownDeletion> =
		deletionSchema.safeParse(content);
	if (!deletion.success) {
		return undefined;
	}
	const { deleted, place }: ShownDeletion = deletion.data;
	return scene([placeMarker(place, deleted ? "deleted-place" : "place")]);
}

function scene(
	markers: Marker[],
	areas: Area[] = [],
	messages: string[] = [],
): Scene {
	return { markers, paths: [], areas, messages };
}

/** A place's marker, labeled with its name; its popup gives the extra lines first, and its selection the name, the id and the position. */
function placeMarker(
	place: ShownPlace,
	kind: MarkerKind = "place",
	extra: readonly PopupLine[] = [],
): Marker {
	const label: string =
		kind === "deleted-place" ? `${place.name} (deleted)` : place.name;
	const lines: PopupLine[] = [
		...extra,
		...coordinateLines(place),
		{ label: "Height", value: formatMeters(place.height) },
	];
	if (place.description !== undefined && place.description !== "") {
		lines.push({ label: "Description", value: place.description });
	}
	if (place.tags.length > 0) {
		lines.push({ label: "Tags", value: place.tags.join(", ") });
	}
	const subject: string =
		kind === "deleted-place" ? "the deleted place" : "the place";
	return {
		kind,
		position: { latitude: place.latitude, longitude: place.longitude },
		label,
		popup: { title: label, lines },
		selection: selectionText(
			`${subject} ${place.name} (id ${place.id}), ${positionText(place)}`,
		),
	};
}

function coordinateLines(point: LatLng): PopupLine[] {
	return [
		{ label: "Latitude", value: formatDegrees(point.latitude) },
		{ label: "Longitude", value: formatDegrees(point.longitude) },
	];
}
