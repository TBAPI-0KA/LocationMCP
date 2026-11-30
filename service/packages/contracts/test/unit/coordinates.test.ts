import { describe, expect, test } from "bun:test";
import {
	COORDINATE_LIMIT,
	ecefPointSchema,
	enuPointSchema,
	frameSchema,
	type LlhPoint,
	llhPointSchema,
} from "../../src/index.ts";
import { issuePaths } from "./support.ts";

describe("llhPointSchema", () => {
	test("height defaults to 0", () => {
		expect(llhPointSchema.parse({ latitude: 10, longitude: 20 })).toEqual({
			latitude: 10,
			longitude: 20,
			height: 0,
		});
	});

	test("accepts the range boundaries", () => {
		const point: LlhPoint = llhPointSchema.parse({
			latitude: -90,
			longitude: 180,
			height: COORDINATE_LIMIT,
		});
		expect(point.height).toBe(1e9);
		expect(
			llhPointSchema.safeParse({ latitude: 90, longitude: -180 }).success,
		).toBe(true);
	});

	test.each([
		[{ latitude: 90.5, longitude: 0 }, "latitude"],
		[{ latitude: -90.0001, longitude: 0 }, "latitude"],
		[{ latitude: 0, longitude: 180.1 }, "longitude"],
		[{ latitude: 0, longitude: -181 }, "longitude"],
		[{ latitude: 0, longitude: 0, height: 1e9 + 1 }, "height"],
		[{ latitude: 0, longitude: 0, height: -1e9 - 1 }, "height"],
		[{ longitude: 0 }, "latitude"],
		[{ latitude: 0 }, "longitude"],
		[{ latitude: "1", longitude: 0 }, "latitude"],
	])("rejects %j at %s", (value: unknown, path: string) => {
		expect(issuePaths(llhPointSchema, value)).toEqual([path]);
	});

	test("rejects infinity, as JSON.parse yields for 1e999, and NaN", () => {
		const value: unknown = JSON.parse('{"latitude":1e999,"longitude":0}');
		expect(issuePaths(llhPointSchema, value)).toEqual(["latitude"]);
		expect(
			issuePaths(llhPointSchema, {
				latitude: 0,
				longitude: 0,
				height: Number.NaN,
			}),
		).toEqual(["height"]);
	});

	test("rejects an unknown member", () => {
		expect(
			issuePaths(llhPointSchema, { latitude: 0, longitude: 0, heigth: 5 }),
		).toEqual([""]);
	});
});

describe("ecefPointSchema", () => {
	test("accepts components up to the bound", () => {
		expect(ecefPointSchema.parse({ x: 1e9, y: -1e9, z: 0 })).toEqual({
			x: 1e9,
			y: -1e9,
			z: 0,
		});
	});

	test("rejects components beyond the bound, infinity and unknown members", () => {
		expect(issuePaths(ecefPointSchema, { x: 1e9 + 1, y: 0, z: 0 })).toEqual([
			"x",
		]);
		expect(
			issuePaths(ecefPointSchema, JSON.parse('{"x":1e999,"y":0,"z":0}')),
		).toEqual(["x"]);
		expect(issuePaths(ecefPointSchema, { x: 0, y: 0 })).toEqual(["z"]);
		expect(issuePaths(ecefPointSchema, { x: 0, y: 0, z: 0, w: 0 })).toEqual([
			"",
		]);
	});
});

describe("enuPointSchema", () => {
	test("bounds and strictness", () => {
		expect(
			enuPointSchema.safeParse({ east: -1e9, north: 1e9, up: 0 }).success,
		).toBe(true);
		expect(
			issuePaths(enuPointSchema, { east: 0, north: -1e9 - 1, up: 0 }),
		).toEqual(["north"]);
		expect(
			issuePaths(enuPointSchema, { east: 0, north: 0, up: 0, x: 1 }),
		).toEqual([""]);
	});
});

describe("frameSchema", () => {
	test("accepts the three frames only", () => {
		for (const frame of ["llh", "ecef", "enu"]) {
			expect(frameSchema.safeParse(frame).success).toBe(true);
		}
		expect(frameSchema.safeParse("utm").success).toBe(false);
	});
});
