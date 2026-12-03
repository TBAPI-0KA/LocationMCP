import { z } from "zod";
import { geodesicPath, geodesicTrack } from "../geometry/paths.ts";
import { formatArea, formatDegrees, formatDistance } from "./format.ts";
import type { LatLng, Marker, Path, PopupLine, Scene } from "./scene.ts";
import { pointSelection, positionText, selectionText } from "./selection.ts";

/** What the map reads of an LLH point. */
const pointSchema: z.ZodType<LatLng> = z.object({
	latitude: z.number(),
	longitude: z.number(),
});

/** Null, which the tools' output schemas allow, reads as an absent member. */
const absentWhenNull: z.ZodType<number | undefined> = z
	.number()
	.nullish()
	.transform((value: number | null | undefined): number | undefined =>
		value === null ? undefined : value,
	);

interface DistanceArguments {
	from: LatLng;
	to: LatLng;
}

interface DistanceResult {
	distance: number;
	method: string;
	initialAzimuth: number | undefined;
	finalAzimuth: number | undefined;
}

interface DestinationArguments {
	origin: LatLng;
	azimuth: number;
	distance: number;
}

interface DestinationResult {
	point: LatLng;
	finalAzimuth: number;
}

interface AreaArguments {
	vertices: [LatLng, LatLng, LatLng, ...LatLng[]];
}

interface AreaResult {
	area: number;
	perimeter: number;
}

const distanceArgumentsSchema: z.ZodType<DistanceArguments> = z.object({
	from: pointSchema,
	to: pointSchema,
});

const distanceResultSchema: z.ZodType<DistanceResult> = z.object({
	distance: z.number(),
	method: z.string(),
	initialAzimuth: absentWhenNull,
	finalAzimuth: absentWhenNull,
});

const destinationArgumentsSchema: z.ZodType<DestinationArguments> = z.object({
	origin: pointSchema,
	azimuth: z.number(),
	distance: z.number(),
});

const destinationResultSchema: z.ZodType<DestinationResult> = z.object({
	point: pointSchema,
	finalAzimuth: z.number(),
});

const areaArgumentsSchema: z.ZodType<AreaArguments> = z.object({
	vertices: z.tuple([pointSchema, pointSchema, pointSchema], pointSchema),
});

const areaResultSchema: z.ZodType<AreaResult> = z.object({
	area: z.number(),
	perimeter: z.number(),
});

/** `measure_distance`: both points and the geodesic between them, whatever the method, labeled with the distance and the method. */
export function distanceScene(
	args: Readonly<Record<string, unknown>>,
	content: unknown,
): Scene | undefined {
	const given: z.ZodSafeParseResult<DistanceArguments> =
		distanceArgumentsSchema.safeParse(args);
	const result: z.ZodSafeParseResult<DistanceResult> =
		distanceResultSchema.safeParse(content);
	if (!given.success || !result.success) {
		return undefined;
	}
	const { from, to }: DistanceArguments = given.data;
	const { distance, method, initialAzimuth, finalAzimuth }: DistanceResult =
		result.data;
	const label: string = `${formatDistance(distance)} (${method})`;
	const values: string[] = [
		`the distance of ${label} from ${positionText(from)} to ${positionText(to)}`,
	];
	if (initialAzimuth !== undefined) {
		values.push(`initial azimuth ${formatDegrees(initialAzimuth)}`);
	}
	if (finalAzimuth !== undefined) {
		values.push(`final azimuth ${formatDegrees(finalAzimuth)}`);
	}
	return scene(
		[
			endMarker("From", from, "Initial azimuth", initialAzimuth),
			endMarker("To", to, "Final azimuth", finalAzimuth),
		],
		{
			points: geodesicPath(from, to),
			label,
			selection: selectionText(values.join(", ")),
		},
	);
}

/** `find_destination`: the origin, the destination and the geodesic between them, labeled with the distance and both azimuths. */
export function destinationScene(
	args: Readonly<Record<string, unknown>>,
	content: unknown,
): Scene | undefined {
	const given: z.ZodSafeParseResult<DestinationArguments> =
		destinationArgumentsSchema.safeParse(args);
	const result: z.ZodSafeParseResult<DestinationResult> =
		destinationResultSchema.safeParse(content);
	if (!given.success || !result.success) {
		return undefined;
	}
	const { origin, azimuth, distance }: DestinationArguments = given.data;
	const { point, finalAzimuth }: DestinationResult = result.data;
	return scene(
		[
			endMarker("Origin", origin, "Initial azimuth", azimuth),
			endMarker("Destination", point, "Final azimuth", finalAzimuth),
		],
		{
			points: geodesicTrack(origin, azimuth, distance),
			label: `${formatDistance(distance)}, azimuth ${formatDegrees(azimuth)} to ${formatDegrees(finalAzimuth)}`,
			selection: selectionText(
				`the path of ${formatDistance(distance)} from ${positionText(origin)} at azimuth ${formatDegrees(azimuth)} to ${positionText(point)}, final azimuth ${formatDegrees(finalAzimuth)}`,
			),
		},
	);
}

/** `measure_area`: the polygon through the vertices with geodesic edges, labeled with the area and the perimeter. */
export function areaScene(
	args: Readonly<Record<string, unknown>>,
	content: unknown,
): Scene | undefined {
	const given: z.ZodSafeParseResult<AreaArguments> =
		areaArgumentsSchema.safeParse(args);
	const result: z.ZodSafeParseResult<AreaResult> =
		areaResultSchema.safeParse(content);
	if (!given.success || !result.success) {
		return undefined;
	}
	const { vertices }: AreaArguments = given.data;
	const boundary: LatLng[] = [];
	let corner: LatLng = vertices[0];
	for (const next of [...vertices.slice(1), corner]) {
		const edge: LatLng[] = geodesicPath(corner, next);
		boundary.push(...edge.slice(0, -1));
		corner = edge.at(-1) ?? corner;
	}
	boundary.push(...aroundPole(vertices, corner));
	const label: string = `${formatArea(result.data.area)}, perimeter ${formatDistance(result.data.perimeter)}`;
	return {
		markers: [],
		paths: [],
		areas: [
			{ boundary, label, selection: selectionText(`the area of ${label}`) },
		],
		messages: [],
	};
}

/**
 * The closing of a polygon that encloses a pole: its unwrapped boundary ends a whole turn away from
 * where it began, so it runs on to the pole and back along it to the first vertex's longitude,
 * which Web Mercator draws as the cap. Nothing for any other polygon.
 */
function aroundPole(vertices: readonly LatLng[], end: LatLng): LatLng[] {
	const first: LatLng = vertices[0] ?? end;
	if (Math.abs(end.longitude - first.longitude) < 180) {
		return [];
	}
	const pole: number =
		vertices.reduce(
			(sum: number, vertex: LatLng): number => sum + vertex.latitude,
			0,
		) >= 0
			? 90
			: -90;
	return [
		end,
		{ latitude: pole, longitude: end.longitude },
		{ latitude: pole, longitude: first.longitude },
	];
}

function scene(markers: Marker[], path: Path): Scene {
	return { markers, paths: [path], areas: [], messages: [] };
}

/** A point of a measurement, with its popup; the azimuth line is left out when there is none. */
function endMarker(
	title: string,
	position: LatLng,
	azimuthLabel: string,
	azimuth: number | undefined,
): Marker {
	const lines: PopupLine[] = [
		{ label: "Latitude", value: formatDegrees(position.latitude) },
		{ label: "Longitude", value: formatDegrees(position.longitude) },
	];
	if (azimuth !== undefined) {
		lines.push({ label: azimuthLabel, value: formatDegrees(azimuth) });
	}
	return {
		kind: "point",
		position,
		popup: { title, lines },
		selection: pointSelection(position),
	};
}
