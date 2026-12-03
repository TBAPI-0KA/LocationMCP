import { describe, expect, test } from "bun:test";
import { formatArea } from "../../../src/scenes/format.ts";
import {
	areaScene,
	destinationScene,
	distanceScene,
} from "../../../src/scenes/measurements.ts";
import type { LatLng, Marker, Scene } from "../../../src/scenes/scene.ts";

const PARIS: Record<string, number> = {
	latitude: 48.8566,
	longitude: 2.3522,
	height: 0,
};
const NEW_YORK: Record<string, number> = {
	latitude: 40.7128,
	longitude: -74.006,
	height: 0,
};

describe("measure_distance", () => {
	const args: Record<string, unknown> = { from: PARIS, to: NEW_YORK };

	test("draws both points and the geodesic, labeled with distance and method, azimuths in the popups", () => {
		const scene: Scene | undefined = distanceScene(args, {
			distance: 5837240.123,
			method: "geodesic",
			initialAzimuth: 291.5,
			finalAzimuth: 232.25,
		});
		expect(
			scene?.markers.map((marker: Marker): LatLng => marker.position),
		).toEqual([
			{ latitude: 48.8566, longitude: 2.3522 },
			{ latitude: 40.7128, longitude: -74.006 },
		]);
		expect(scene?.markers[0]?.popup?.lines.at(-1)).toEqual({
			label: "Initial azimuth",
			value: "291.500000°",
		});
		expect(scene?.markers[1]?.popup?.lines.at(-1)).toEqual({
			label: "Final azimuth",
			value: "232.250000°",
		});
		expect(scene?.paths).toHaveLength(1);
		expect(scene?.paths[0]?.label).toBe("5837.240 km (geodesic)");
		expect(scene?.paths[0]?.points.at(-1)).toEqual({
			latitude: 40.7128,
			longitude: -74.006,
		});
		expect(scene?.paths[0]?.selection).toBe(
			"Selected on the map: the distance of 5837.240 km (geodesic) from latitude 48.856600, longitude 2.352200 to latitude 40.712800, longitude -74.006000, initial azimuth 291.500000°, final azimuth 232.250000°.",
		);
		expect(scene?.markers[1]?.selection).toBe(
			"Selected on the map: the point at latitude 40.712800, longitude -74.006000.",
		);
	});

	test("draws the same without azimuths for a chord, and reads null azimuths as absent", () => {
		for (const azimuths of [{}, { initialAzimuth: null, finalAzimuth: null }]) {
			const scene: Scene | undefined = distanceScene(args, {
				distance: 5800000,
				method: "chord",
				...azimuths,
			});
			expect(scene?.paths[0]?.label).toBe("5800.000 km (chord)");
			expect(scene?.paths[0]?.selection).toBe(
				"Selected on the map: the distance of 5800.000 km (chord) from latitude 48.856600, longitude 2.352200 to latitude 40.712800, longitude -74.006000.",
			);
			expect(scene?.markers[0]?.popup?.lines).toHaveLength(2);
			expect(scene?.markers[1]?.popup?.lines).toHaveLength(2);
		}
	});

	test("cannot draw without an argument or the distance", () => {
		expect(
			distanceScene({ from: PARIS }, { distance: 1, method: "geodesic" }),
		).toBeUndefined();
		expect(distanceScene(args, { method: "geodesic" })).toBeUndefined();
	});
});

describe("find_destination", () => {
	const args: Record<string, unknown> = {
		origin: { latitude: 0, longitude: 0, height: 0 },
		azimuth: 90,
		distance: 100_000,
	};
	const result: Record<string, unknown> = {
		point: { latitude: 0, longitude: 0.898315, height: 0 },
		finalAzimuth: 90,
	};

	test("draws the origin, the destination from the result and the geodesic between them", () => {
		const scene: Scene | undefined = destinationScene(args, result);
		expect(
			scene?.markers.map((marker: Marker): LatLng => marker.position),
		).toEqual([
			{ latitude: 0, longitude: 0 },
			{ latitude: 0, longitude: 0.898315 },
		]);
		expect(scene?.paths[0]?.label).toBe(
			"100.000 km, azimuth 90.000000° to 90.000000°",
		);
		expect(scene?.paths[0]?.points).toHaveLength(2);
		expect(scene?.paths[0]?.selection).toBe(
			"Selected on the map: the path of 100.000 km from latitude 0.000000, longitude 0.000000 at azimuth 90.000000° to latitude 0.000000, longitude 0.898315, final azimuth 90.000000°.",
		);
		expect(scene?.markers[0]?.popup?.lines.at(-1)?.label).toBe(
			"Initial azimuth",
		);
		expect(scene?.markers[1]?.popup?.lines.at(-1)?.label).toBe("Final azimuth");
	});

	test("draws a trip past the antipode the way it went, not the short way back", () => {
		const scene: Scene | undefined = destinationScene(
			{ ...args, distance: 25_000_000 },
			{
				point: { latitude: 0, longitude: -135.421, height: 0 },
				finalAzimuth: 90,
			},
		);
		expect(scene?.paths[0]?.points.at(-1)?.longitude).toBeCloseTo(224.579, 2);
	});

	test("cannot draw without the azimuth or the destination", () => {
		expect(
			destinationScene({ ...args, azimuth: undefined }, result),
		).toBeUndefined();
		expect(destinationScene(args, {})).toBeUndefined();
	});
});

describe("measure_area", () => {
	const vertices: Record<string, number>[] = [
		{ latitude: 0, longitude: 0, height: 0 },
		{ latitude: 0, longitude: 2, height: 0 },
		{ latitude: 2, longitude: 2, height: 0 },
		{ latitude: 2, longitude: 0, height: 0 },
	];

	test("draws the polygon through the vertices with densified edges, labeled with area and perimeter", () => {
		const scene: Scene | undefined = areaScene(
			{ vertices },
			{ area: 49_000_000_000, perimeter: 888_000 },
		);
		expect(scene?.markers).toEqual([]);
		expect(scene?.areas).toHaveLength(1);
		const boundary: readonly LatLng[] = scene?.areas[0]?.boundary ?? [];
		expect(boundary.length).toBeGreaterThan(4 * 2);
		expect(boundary[0]).toEqual({ latitude: 0, longitude: 0 });
		expect(boundary).toContainEqual({ latitude: 2, longitude: 2 });
		expect(boundary.at(-1)).not.toEqual(boundary[0]);
		expect(scene?.areas[0]?.label).toBe("49000.000 km², perimeter 888.000 km");
		expect(scene?.areas[0]?.selection).toBe(
			"Selected on the map: the area of 49000.000 km², perimeter 888.000 km.",
		);
	});

	test("closes a polygon around a pole through the pole", () => {
		const scene: Scene | undefined = areaScene(
			{
				vertices: [0, 90, 180, -90].map(
					(longitude: number): Record<string, number> => ({
						latitude: 80,
						longitude,
					}),
				),
			},
			{ area: 1, perimeter: 1 },
		);
		const boundary: readonly LatLng[] = scene?.areas[0]?.boundary ?? [];
		expect(boundary.at(-2)).toEqual({ latitude: 90, longitude: 360 });
		expect(boundary.at(-1)).toEqual({ latitude: 90, longitude: 0 });
	});

	test("cannot draw with fewer than three vertices or without the area", () => {
		expect(
			areaScene({ vertices: vertices.slice(0, 2) }, { area: 1, perimeter: 1 }),
		).toBeUndefined();
		expect(areaScene({ vertices }, { perimeter: 1 })).toBeUndefined();
	});
});

describe("formatArea", () => {
	test("reads square meters below 1 km² and square kilometers from there on", () => {
		expect(formatArea(1234.5)).toBe("1234.500 m²");
		expect(formatArea(999_999.9996)).toBe("1.000 km²");
		expect(formatArea(2_500_000)).toBe("2.500 km²");
	});
});
