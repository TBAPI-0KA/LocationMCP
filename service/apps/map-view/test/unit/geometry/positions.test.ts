import { describe, expect, test } from "bun:test";
import type { Enu, Llh } from "@location-mcp/geodesy";
import { enuToLlh, llhToEcef } from "@location-mcp/geodesy";
import { positionOf } from "../../../src/geometry/positions.ts";
import type { LatLng } from "../../../src/scenes/scene.ts";

const ORIGIN: Llh = { latitude: 48.8584, longitude: 2.2945, height: 35 };

describe("positionOf", () => {
	test("takes an LLH point as it is, without its height", () => {
		expect(
			positionOf(
				{
					frame: "llh",
					point: { latitude: 48.8584, longitude: 2.2945, height: 330 },
				},
				undefined,
			),
		).toEqual({ latitude: 48.8584, longitude: 2.2945 });
	});

	test("computes an ECEF point's position", () => {
		const position: LatLng | undefined = positionOf(
			{ frame: "ecef", point: { x: 6378137, y: 0, z: 0 } },
			undefined,
		);
		expect(position?.latitude).toBeCloseTo(0, 9);
		expect(position?.longitude).toBeCloseTo(0, 9);
		const back: LatLng | undefined = positionOf(
			{ frame: "ecef", point: llhToEcef(ORIGIN) },
			undefined,
		);
		expect(back?.latitude).toBeCloseTo(ORIGIN.latitude, 9);
		expect(back?.longitude).toBeCloseTo(ORIGIN.longitude, 9);
	});

	test("computes an ENU point's position around its origin", () => {
		const point: Enu = { east: 120, north: -80, up: 5 };
		const expected: Llh = enuToLlh(point, ORIGIN);
		expect(positionOf({ frame: "enu", point }, ORIGIN)).toEqual({
			latitude: expected.latitude,
			longitude: expected.longitude,
		});
		expect(
			positionOf({ frame: "enu", point: { east: 0, north: 0, up: 0 } }, ORIGIN)
				?.latitude,
		).toBeCloseTo(ORIGIN.latitude, 9);
	});

	test("has no position for an ENU point without an origin", () => {
		expect(
			positionOf(
				{ frame: "enu", point: { east: 1, north: 2, up: 3 } },
				undefined,
			),
		).toBeUndefined();
	});
});
