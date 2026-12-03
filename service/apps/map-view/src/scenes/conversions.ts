import type { Ecef, Enu, Llh } from "@location-mcp/geodesy";
import { z } from "zod";
import type { FramedPoint } from "../geometry/positions.ts";
import { positionOf } from "../geometry/positions.ts";
import { formatDegrees, formatMeters } from "./format.ts";
import type { LatLng, Marker, PopupLine, Scene } from "./scene.ts";
import { pointSelection } from "./selection.ts";

type Frame = FramedPoint["frame"];

/** Where the points of a completed job are, whatever their number. */
export function jobResultUri(jobId: string): string {
	return `location://jobs/${jobId}/result`;
}

const llhSchema: z.ZodType<Llh> = z.object({
	latitude: z.number(),
	longitude: z.number(),
	height: z.number().default(0),
});

const ecefSchema: z.ZodType<Ecef> = z.object({
	x: z.number(),
	y: z.number(),
	z: z.number(),
});

const enuSchema: z.ZodType<Enu> = z.object({
	east: z.number(),
	north: z.number(),
	up: z.number(),
});

const frameSchema: z.ZodType<Frame> = z.enum(["llh", "ecef", "enu"]);

/** Null, which the tools' output schemas allow, reads as an absent member. */
const absentWhenNull: z.ZodType<Llh | undefined> = llhSchema
	.nullish()
	.transform((value: Llh | null | undefined): Llh | undefined =>
		value === null ? undefined : value,
	);

interface SingleArguments {
	from: Frame;
	to: Frame;
	point: unknown;
	origin: Llh | undefined;
}

interface SingleResult {
	point: unknown;
}

interface PointsArguments {
	points?: unknown[] | undefined;
}

interface Job {
	id: string;
	status: string;
	from: Frame;
	to: Frame;
	origin: Llh | undefined;
	total: number;
}

interface BatchResult {
	job: Job;
	points: unknown[] | undefined;
}

const singleArgumentsSchema: z.ZodType<SingleArguments> = z.object({
	from: frameSchema,
	to: frameSchema,
	point: z.unknown(),
	origin: absentWhenNull,
});

const singleResultSchema: z.ZodType<SingleResult> = z.object({
	point: z.unknown(),
});

const pointsArgumentsSchema: z.ZodType<PointsArguments> = z.object({
	points: z.array(z.unknown()).optional(),
});

const batchResultSchema: z.ZodType<BatchResult> = z.object({
	job: z.object({
		id: z.string(),
		status: z.string(),
		from: frameSchema,
		to: frameSchema,
		origin: absentWhenNull,
		total: z.number(),
	}),
	points: z
		.array(z.unknown())
		.nullish()
		.transform((value: unknown[] | null | undefined): unknown[] | undefined =>
			value === null ? undefined : value,
		),
});

const POINT_SCHEMAS: Readonly<Record<Frame, z.ZodType<Llh | Ecef | Enu>>> = {
	llh: llhSchema,
	ecef: ecefSchema,
	enu: enuSchema,
};

/** A point in the frame the call names; undefined when the value is not a point of it. */
function framedPoint(frame: Frame, value: unknown): FramedPoint | undefined {
	const parsed: z.ZodSafeParseResult<Llh | Ecef | Enu> =
		POINT_SCHEMAS[frame].safeParse(value);
	return parsed.success
		? ({ frame, point: parsed.data } as FramedPoint)
		: undefined;
}

/** The points in the frame, all or none. */
function framedPoints(
	frame: Frame,
	values: readonly unknown[],
): FramedPoint[] | undefined {
	const points: FramedPoint[] = [];
	for (const value of values) {
		const point: FramedPoint | undefined = framedPoint(frame, value);
		if (point === undefined) {
			return undefined;
		}
		points.push(point);
	}
	return points;
}

/** The frames in the order a position is taken from: LLH, then ECEF, then ENU. */
const PLACING_ORDER: readonly Frame[] = ["llh", "ecef", "enu"];

/** A conversion: the point as the call gave it, if it did, and as it came out. */
interface Conversion {
	input: FramedPoint | undefined;
	output: FramedPoint;
}

/** The conversion's position by its LLH side, else its ECEF side, else its ENU side with the origin. */
function conversionPosition(
	conversion: Conversion,
	origin: Llh | undefined,
): LatLng | undefined {
	const sides: FramedPoint[] = [
		...(conversion.input === undefined ? [] : [conversion.input]),
		conversion.output,
	].sort(
		(a: FramedPoint, b: FramedPoint): number =>
			PLACING_ORDER.indexOf(a.frame) - PLACING_ORDER.indexOf(b.frame),
	);
	return sides[0] === undefined ? undefined : positionOf(sides[0], origin);
}

/** `convert_coordinates`: the point at its position, and the origin of an ENU conversion. */
export function conversionScene(
	args: Readonly<Record<string, unknown>>,
	content: unknown,
): Scene | undefined {
	const given: z.ZodSafeParseResult<SingleArguments> =
		singleArgumentsSchema.safeParse(args);
	const result: z.ZodSafeParseResult<SingleResult> =
		singleResultSchema.safeParse(content);
	if (!given.success || !result.success) {
		return undefined;
	}
	const { from, to, point, origin }: SingleArguments = given.data;
	const input: FramedPoint | undefined = framedPoint(from, point);
	const output: FramedPoint | undefined = framedPoint(to, result.data.point);
	if (input === undefined || output === undefined) {
		return undefined;
	}
	const position: LatLng | undefined = conversionPosition(
		{ input, output },
		origin,
	);
	if (position === undefined) {
		return unplacedScene(1);
	}
	return {
		markers: [
			{
				kind: "point",
				position,
				popup: {
					title: "Converted point",
					lines: coordinateLines({ input, output }),
				},
				selection: pointSelection(position),
			},
			...originMarkers(from, to, origin),
		],
		paths: [],
		areas: [],
		messages: [],
	};
}

/** `convert_points`: the converted points at their positions, paired with the arguments' points. */
export function pointsScene(
	args: Readonly<Record<string, unknown>>,
	content: unknown,
): Scene | undefined {
	const given: z.ZodSafeParseResult<PointsArguments> =
		pointsArgumentsSchema.safeParse(args);
	return given.success ? batchScene(given.data.points, content) : undefined;
}

/** `convert_file`: the converted points at their positions; the arguments hold none. */
export function fileScene(
	_args: Readonly<Record<string, unknown>>,
	content: unknown,
): Scene | undefined {
	return batchScene(undefined, content);
}

/** The resource that holds a completed batch's points, when its structured content does not carry them. */
export function missingPointsResource(content: unknown): string | undefined {
	const result: z.ZodSafeParseResult<BatchResult> =
		batchResultSchema.safeParse(content);
	return result.success &&
		result.data.job.status === "completed" &&
		result.data.points === undefined
		? jobResultUri(result.data.job.id)
		: undefined;
}

function batchScene(
	inputValues: readonly unknown[] | undefined,
	content: unknown,
): Scene | undefined {
	const result: z.ZodSafeParseResult<BatchResult> =
		batchResultSchema.safeParse(content);
	if (!result.success) {
		return undefined;
	}
	const { job, points }: BatchResult = result.data;
	if (points === undefined) {
		return {
			markers: [],
			paths: [],
			areas: [],
			// Only a completed job has a result to point at.
			messages: [
				job.status === "completed"
					? `The ${String(job.total)} points of job ${job.id} are at ${jobResultUri(job.id)}, which the map cannot read through this host.`
					: `Job ${job.id} is ${job.status}: the map draws the points of a completed job.`,
			],
		};
	}
	const outputs: FramedPoint[] | undefined = framedPoints(job.to, points);
	const inputs: FramedPoint[] | undefined =
		inputValues?.length === points.length
			? framedPoints(job.from, inputValues)
			: undefined;
	if (outputs === undefined) {
		return undefined;
	}
	const markers: Marker[] = [];
	let unplaced: number = 0;
	outputs.forEach((output: FramedPoint, index: number): void => {
		const input: FramedPoint | undefined = inputs?.[index];
		const position: LatLng | undefined = conversionPosition(
			{ input, output },
			job.origin,
		);
		if (position === undefined) {
			unplaced++;
			return;
		}
		markers.push({
			kind: "point",
			position,
			popup: {
				title: `Point ${String(index + 1)} of ${String(outputs.length)}`,
				lines: coordinateLines({ input, output }),
			},
			selection: pointSelection(position),
		});
	});
	if (markers.length === 0 && unplaced > 0) {
		return unplacedScene(unplaced);
	}
	return {
		markers: [...markers, ...originMarkers(job.from, job.to, job.origin)],
		paths: [],
		areas: [],
		messages: unplaced === 0 ? [] : unplacedScene(unplaced).messages,
	};
}

function unplacedScene(count: number): Scene {
	return {
		markers: [],
		paths: [],
		areas: [],
		messages: [
			count === 1
				? "The map cannot place the point: it is in the ENU frame and the call gave no origin."
				: `The map cannot place ${String(count)} points: they are in the ENU frame and the job has no origin.`,
		],
	};
}

/** The origin of an ENU conversion, as a marker of its own. */
function originMarkers(
	from: Frame,
	to: Frame,
	origin: Llh | undefined,
): Marker[] {
	if (origin === undefined || (from !== "enu" && to !== "enu")) {
		return [];
	}
	return [
		{
			kind: "origin",
			position: { latitude: origin.latitude, longitude: origin.longitude },
			popup: {
				title: "ENU origin",
				lines: coordinateLines({
					input: undefined,
					output: { frame: "llh", point: origin },
				}),
			},
			selection: pointSelection(origin),
		},
	];
}

/** A popup line for each frame the view knows of the conversion, the input first. */
function coordinateLines(conversion: Conversion): PopupLine[] {
	const known: FramedPoint[] = [conversion.input, conversion.output].flatMap(
		(point: FramedPoint | undefined): FramedPoint[] =>
			point === undefined ? [] : [point],
	);
	return known
		.filter(
			(point: FramedPoint, index: number): boolean =>
				known.findIndex(
					(other: FramedPoint): boolean => other.frame === point.frame,
				) === index,
		)
		.map(
			(point: FramedPoint): PopupLine => ({
				label: point.frame.toUpperCase(),
				value: describe(point),
			}),
		);
}

function describe(framed: FramedPoint): string {
	switch (framed.frame) {
		case "llh":
			return `${formatDegrees(framed.point.latitude)}, ${formatDegrees(framed.point.longitude)}, ${formatMeters(framed.point.height)}`;
		case "ecef":
			return `x ${formatMeters(framed.point.x)}, y ${formatMeters(framed.point.y)}, z ${formatMeters(framed.point.z)}`;
		case "enu":
			return `east ${formatMeters(framed.point.east)}, north ${formatMeters(framed.point.north)}, up ${formatMeters(framed.point.up)}`;
	}
}
