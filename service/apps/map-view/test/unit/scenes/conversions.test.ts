import { describe, expect, test } from "bun:test";
import type { Ecef, Enu, Llh } from "@location-mcp/geodesy";
import { enuToLlh, llhToEcef } from "@location-mcp/geodesy";
import {
	conversionScene,
	fileScene,
	jobResultUri,
	missingPointsResource,
	pointsScene,
} from "../../../src/scenes/conversions.ts";
import type { Marker, PopupLine, Scene } from "../../../src/scenes/scene.ts";

const EIFFEL: Record<string, number> = {
	latitude: 48.8584,
	longitude: 2.2945,
	height: 35,
};

function job(overrides: Record<string, unknown>): Record<string, unknown> {
	return {
		id: "job-1",
		status: "completed",
		from: "llh",
		to: "ecef",
		total: 1,
		processed: 1,
		...overrides,
	};
}

function lines(marker: Marker | undefined): string[] {
	return (marker?.popup?.lines ?? []).map(
		(line: PopupLine): string => line.label,
	);
}

describe("convert_coordinates", () => {
	test("places an LLH to ECEF conversion by its LLH side, with both frames in the popup", () => {
		const scene: Scene | undefined = conversionScene(
			{ from: "llh", to: "ecef", point: EIFFEL },
			{
				point: llhToEcef({ latitude: 48.8584, longitude: 2.2945, height: 35 }),
			},
		);
		expect(scene?.markers).toHaveLength(1);
		expect(scene?.markers[0]?.kind).toBe("point");
		expect(scene?.markers[0]?.position).toEqual({
			latitude: 48.8584,
			longitude: 2.2945,
		});
		expect(lines(scene?.markers[0])).toEqual(["LLH", "ECEF"]);
		expect(scene?.markers[0]?.selection).toBe(
			"Selected on the map: the point at latitude 48.858400, longitude 2.294500.",
		);
	});

	test("places an ECEF to ENU conversion by its ECEF side and marks the origin", () => {
		const ecef: Ecef = llhToEcef({
			latitude: 48.86,
			longitude: 2.3,
			height: 0,
		});
		const scene: Scene | undefined = conversionScene(
			{ from: "ecef", to: "enu", point: ecef, origin: EIFFEL },
			{ point: { east: 100, north: 200, up: 3 } },
		);
		expect(scene?.markers.map((marker: Marker): string => marker.kind)).toEqual(
			["point", "origin"],
		);
		expect(scene?.markers[0]?.position.latitude).toBeCloseTo(48.86, 9);
		expect(scene?.markers[1]?.position).toEqual({
			latitude: 48.8584,
			longitude: 2.2945,
		});
		expect(scene?.markers[1]?.selection).toBe(
			"Selected on the map: the point at latitude 48.858400, longitude 2.294500.",
		);
		expect(lines(scene?.markers[0])).toEqual(["ECEF", "ENU"]);
	});

	test("places an ENU to LLH conversion by its LLH side without an origin, and draws no origin marker", () => {
		const scene: Scene | undefined = conversionScene(
			{ from: "enu", to: "llh", point: { east: 1, north: 2, up: 3 } },
			{ point: EIFFEL },
		);
		expect(scene?.markers.map((marker: Marker): string => marker.kind)).toEqual(
			["point"],
		);
	});

	test("places an LLH to ENU conversion by its LLH side", () => {
		const scene: Scene | undefined = conversionScene(
			{ from: "llh", to: "enu", point: EIFFEL, origin: EIFFEL },
			{ point: { east: 0, north: 0, up: 0 } },
		);
		expect(scene?.markers[0]?.position).toEqual({
			latitude: 48.8584,
			longitude: 2.2945,
		});
		expect(scene?.markers[1]?.kind).toBe("origin");
	});

	test("places an ENU to ENU conversion around the origin", () => {
		const point: Enu = { east: 100, north: 50, up: 0 };
		const scene: Scene | undefined = conversionScene(
			{ from: "enu", to: "enu", point, origin: EIFFEL },
			{ point },
		);
		const expected: Llh = enuToLlh(point, {
			latitude: 48.8584,
			longitude: 2.2945,
			height: 35,
		});
		expect(scene?.markers[0]?.position.latitude).toBe(expected.latitude);
		expect(lines(scene?.markers[0])).toEqual(["ENU"]);
	});

	test("draws nothing and says so for ENU to ENU without an origin", () => {
		const point: Enu = { east: 1, north: 2, up: 3 };
		const scene: Scene | undefined = conversionScene(
			{ from: "enu", to: "enu", point },
			{ point },
		);
		expect(scene?.markers).toEqual([]);
		expect(scene?.messages).toHaveLength(1);
		expect(scene?.messages[0]).toContain("cannot place the point");
	});

	test("has no scene when the arguments or the content lack what it needs", () => {
		expect(conversionScene({}, { point: EIFFEL })).toBeUndefined();
		expect(
			conversionScene({ from: "llh", to: "ecef", point: EIFFEL }, {}),
		).toBeUndefined();
		expect(
			conversionScene(
				{ from: "llh", to: "ecef", point: EIFFEL },
				{ point: { latitude: 1 } },
			),
		).toBeUndefined();
	});
});

describe("convert_points", () => {
	const inputs: Record<string, number>[] = Array.from(
		{ length: 40 },
		(_: unknown, index: number) => ({
			latitude: index,
			longitude: index * 2,
			height: 0,
		}),
	);
	const outputs: Ecef[] = inputs.map(
		(point: Record<string, number>): Ecef =>
			llhToEcef({
				latitude: point["latitude"] ?? 0,
				longitude: point["longitude"] ?? 0,
				height: 0,
			}),
	);

	test("draws a marker per point at its input, in input order, its index in the popup", () => {
		const scene: Scene | undefined = pointsScene(
			{ from: "llh", to: "ecef", points: inputs },
			{ job: job({ total: 40 }), points: outputs },
		);
		expect(scene?.markers).toHaveLength(40);
		expect(scene?.markers[6]?.position).toEqual({
			latitude: 6,
			longitude: 12,
		});
		expect(scene?.markers[6]?.label).toBeUndefined();
		expect(scene?.markers[6]?.popup?.title).toBe("Point 7 of 40");
		expect(lines(scene?.markers[6])).toEqual(["LLH", "ECEF"]);
		expect(scene?.markers[6]?.selection).toBe(
			"Selected on the map: the point at latitude 6.000000, longitude 12.000000.",
		);
	});

	test("places points by their ECEF output when the arguments' points mismatch", () => {
		const many: Ecef[] = Array.from(
			{ length: 101 },
			(): Ecef => outputs[0] ?? { x: 0, y: 0, z: 0 },
		);
		const scene: Scene | undefined = pointsScene(
			{ from: "llh", to: "ecef", points: inputs },
			{ job: job({ total: 101 }), points: many },
		);
		expect(scene?.markers).toHaveLength(101);
		expect(scene?.markers[0]?.label).toBeUndefined();
		expect(lines(scene?.markers[0])).toEqual(["ECEF"]);
	});

	test("places LLH to ENU points around the job's origin and marks it", () => {
		const scene: Scene | undefined = pointsScene(
			{ from: "llh", to: "enu", points: [EIFFEL] },
			{
				job: job({ to: "enu", origin: EIFFEL }),
				points: [{ east: 0, north: 0, up: 0 }],
			},
		);
		expect(scene?.markers.map((marker: Marker): string => marker.kind)).toEqual(
			["point", "origin"],
		);
	});

	test("leaves out the ENU points it cannot place and counts them", () => {
		const scene: Scene | undefined = pointsScene(
			{
				from: "enu",
				to: "enu",
				points: [
					{ east: 1, north: 1, up: 1 },
					{ east: 2, north: 2, up: 2 },
				],
			},
			{
				job: job({ from: "enu", to: "enu", total: 2 }),
				points: [
					{ east: 1, north: 1, up: 1 },
					{ east: 2, north: 2, up: 2 },
				],
			},
		);
		expect(scene?.markers).toEqual([]);
		expect(scene?.messages[0]).toContain("cannot place 2 points");
	});

	test("has no scene for content without a job or with points of another frame", () => {
		expect(pointsScene({ points: inputs }, {})).toBeUndefined();
		expect(
			pointsScene({}, { job: job({}), points: [{ latitude: 1 }] }),
		).toBeUndefined();
	});
});

describe("convert_file", () => {
	test("draws the result's points around the job's origin", () => {
		const scene: Scene | undefined = fileScene(
			{ path: "/data/in.csv", to: "enu", origin: EIFFEL },
			{
				job: job({ to: "enu", origin: EIFFEL, total: 2 }),
				points: [
					{ east: 0, north: 0, up: 0 },
					{ east: 100, north: 0, up: 0 },
				],
			},
		);
		expect(scene?.markers.map((marker: Marker): string => marker.kind)).toEqual(
			["point", "point", "origin"],
		);
		expect(scene?.markers[1]?.position.longitude).toBeGreaterThan(2.2945);
		expect(lines(scene?.markers[1])).toEqual(["ENU"]);
	});

	test("names the resource, the job and its count when the content has no points", () => {
		const scene: Scene | undefined = fileScene(
			{ path: "/data/in.csv", to: "ecef" },
			{ job: job({ total: 1000 }) },
		);
		expect(scene?.markers).toEqual([]);
		expect(scene?.messages[0]).toContain(
			"The 1000 points of job job-1 are at location://jobs/job-1/result",
		);
	});

	test("names the status, not a resource, of a job that did not complete", () => {
		const scene: Scene | undefined = fileScene(
			{ path: "/data/in.csv", to: "ecef" },
			{ job: job({ status: "running", total: 1000 }) },
		);
		expect(scene?.messages).toEqual([
			"Job job-1 is running: the map draws the points of a completed job.",
		]);
	});
});

describe("missingPointsResource", () => {
	test("names the result of a completed job without points only", () => {
		expect(missingPointsResource({ job: job({}) })).toBe(jobResultUri("job-1"));
		expect(missingPointsResource({ job: job({}), points: [] })).toBeUndefined();
		expect(
			missingPointsResource({ job: job({ status: "running" }) }),
		).toBeUndefined();
		expect(missingPointsResource({})).toBeUndefined();
	});
});
