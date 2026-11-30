import { describe, expect, test } from "bun:test";
import {
	type BatchConversionRequest,
	type ConversionRequest,
	conversionRequestSchema,
	conversionResultSchema,
	createBatchConversionRequestSchema,
} from "../../src/index.ts";
import { issuePaths } from "./support.ts";

const ORIGIN: object = { latitude: 48.85, longitude: 2.29 };
const LLH: object = { latitude: 1, longitude: 2 };

function pointOf(frame: string): object {
	if (frame === "enu") {
		return { east: 0, north: 0, up: 0 };
	}
	return frame === "ecef" ? { x: 1, y: 2, z: 3 } : LLH;
}

describe("conversionRequestSchema", () => {
	test("parses an LLH point and defaults its height", () => {
		const request: ConversionRequest = conversionRequestSchema.parse({
			from: "llh",
			to: "ecef",
			point: { latitude: 10, longitude: 20 },
		});
		expect(request).toEqual({
			from: "llh",
			to: "ecef",
			point: { latitude: 10, longitude: 20, height: 0 },
		});
	});

	test("the shape of point follows from", () => {
		for (const from of ["llh", "ecef", "enu"]) {
			expect(
				conversionRequestSchema.safeParse({
					from,
					to: "llh",
					origin: ORIGIN,
					point: pointOf(from),
				}).success,
			).toBe(true);
		}
		expect(
			issuePaths(conversionRequestSchema, {
				from: "ecef",
				to: "llh",
				point: LLH,
			}),
		).toContain("point.x");
	});

	test("an unknown from fails at from", () => {
		expect(
			issuePaths(conversionRequestSchema, {
				from: "utm",
				to: "llh",
				point: {},
			}),
		).toEqual(["from"]);
	});

	test.each([
		["llh", "enu"],
		["enu", "llh"],
		["enu", "enu"],
		["ecef", "enu"],
	])("requires origin converting from %s to %s", (from: string, to: string) => {
		const point: object = pointOf(from);
		expect(issuePaths(conversionRequestSchema, { from, to, point })).toEqual([
			"origin",
		]);
		expect(
			conversionRequestSchema.safeParse({ from, to, point, origin: ORIGIN })
				.success,
		).toBe(true);
	});

	test("origin is optional and ignored between llh and ecef", () => {
		expect(
			conversionRequestSchema.safeParse({ from: "llh", to: "ecef", point: LLH })
				.success,
		).toBe(true);
		expect(
			conversionRequestSchema.safeParse({
				from: "llh",
				to: "ecef",
				point: LLH,
				origin: ORIGIN,
			}).success,
		).toBe(true);
	});

	test("validates the point and the origin", () => {
		expect(
			issuePaths(conversionRequestSchema, {
				from: "llh",
				to: "ecef",
				point: { latitude: 90.5, longitude: 0 },
			}),
		).toEqual(["point.latitude"]);
		expect(
			issuePaths(conversionRequestSchema, {
				from: "llh",
				to: "ecef",
				point: LLH,
				origin: { latitude: 91, longitude: 0 },
			}),
		).toEqual(["origin.latitude"]);
		expect(
			issuePaths(
				conversionRequestSchema,
				JSON.parse(
					'{"from":"ecef","to":"llh","point":{"x":1e999,"y":0,"z":0}}',
				),
			),
		).toEqual(["point.x"]);
	});

	test("rejects unknown members at both levels", () => {
		expect(
			issuePaths(conversionRequestSchema, {
				from: "llh",
				to: "ecef",
				point: { latitude: 0, longitude: 0, heigth: 1 },
			}),
		).toEqual(["point"]);
		expect(
			issuePaths(conversionRequestSchema, {
				from: "llh",
				to: "ecef",
				point: LLH,
				extra: 1,
			}),
		).toEqual([""]);
	});
});

describe("createBatchConversionRequestSchema", () => {
	const schema: ReturnType<typeof createBatchConversionRequestSchema> =
		createBatchConversionRequestSchema(3);

	test("accepts 1 to the maximum points", () => {
		const request: BatchConversionRequest = schema.parse({
			from: "llh",
			to: "ecef",
			points: [LLH, LLH, LLH],
		});
		expect(request.points).toHaveLength(3);
		expect(
			schema.safeParse({ from: "llh", to: "ecef", points: [LLH] }).success,
		).toBe(true);
	});

	test("the maximum comes from the factory", () => {
		const four: object[] = [LLH, LLH, LLH, LLH];
		expect(
			issuePaths(schema, { from: "llh", to: "ecef", points: four }),
		).toEqual(["points"]);
		expect(
			createBatchConversionRequestSchema(4).safeParse({
				from: "llh",
				to: "ecef",
				points: four,
			}).success,
		).toBe(true);
	});

	test("rejects an empty batch", () => {
		expect(issuePaths(schema, { from: "llh", to: "ecef", points: [] })).toEqual(
			["points"],
		);
	});

	test("reports an invalid point at its index", () => {
		expect(
			issuePaths(schema, {
				from: "llh",
				to: "ecef",
				points: [LLH, LLH, { latitude: 91, longitude: 0 }],
			}),
		).toEqual(["points.2.latitude"]);
	});

	test("points follow from, and origin follows the single rule", () => {
		expect(
			schema.safeParse({
				from: "ecef",
				to: "llh",
				points: [{ x: 1, y: 2, z: 3 }],
			}).success,
		).toBe(true);
		expect(
			issuePaths(schema, { from: "llh", to: "enu", points: [LLH] }),
		).toEqual(["origin"]);
		expect(
			schema.safeParse({
				from: "enu",
				to: "llh",
				origin: ORIGIN,
				points: [{ east: 0, north: 0, up: 0 }],
			}).success,
		).toBe(true);
		expect(
			issuePaths(schema, { from: "llh", to: "ecef", points: [LLH], extra: 1 }),
		).toEqual([""]);
	});
});

describe("conversionResultSchema", () => {
	test("parses a point of each frame", () => {
		for (const point of [
			{ latitude: 1, longitude: 2, height: 3 },
			{ x: 1, y: 2, z: 3 },
			{ east: 1, north: 2, up: 3 },
		]) {
			expect(conversionResultSchema.parse({ point })).toEqual({ point });
		}
	});
});
