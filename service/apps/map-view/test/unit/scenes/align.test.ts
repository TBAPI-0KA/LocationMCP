import { describe, expect, test } from "bun:test";
import { alignLongitudes } from "../../../src/scenes/align.ts";
import type { LatLng, Marker, Scene } from "../../../src/scenes/scene.ts";

function marker(latitude: number, longitude: number): Marker {
	return { kind: "place", position: { latitude, longitude } };
}

function scene(parts: Partial<Scene>): Scene {
	return { markers: [], paths: [], areas: [], messages: [], ...parts };
}

function longitudes(points: readonly LatLng[]): number[] {
	return points.map((point: LatLng): number => point.longitude);
}

describe("alignLongitudes", (): void => {
	test("leaves a scene away from the antimeridian as it is", (): void => {
		const original: Scene = scene({
			markers: [marker(48.8584, 2.2945), marker(51.5007, -0.1246)],
			paths: [
				{
					points: [
						{ latitude: 0, longitude: -10 },
						{ latitude: 0, longitude: 10 },
					],
				},
			],
		});

		expect(alignLongitudes(original)).toEqual(original);
	});

	test("brings markers on both sides of the antimeridian next to each other", (): void => {
		const aligned: Scene = alignLongitudes(
			scene({ markers: [marker(-17, 179), marker(-14, -179)] }),
		);

		expect(
			aligned.markers.map((each: Marker): number => each.position.longitude),
		).toEqual([179, 181]);
	});

	test("moves an end marker next to the unwrapped end of its path", (): void => {
		const aligned: Scene = alignLongitudes(
			scene({
				markers: [marker(0, 170), marker(0, -170)],
				paths: [
					{
						points: [
							{ latitude: 0, longitude: 170 },
							{ latitude: 0, longitude: 180 },
							{ latitude: 0, longitude: 190 },
						],
					},
				],
			}),
		);

		expect(
			aligned.markers.map((each: Marker): number => each.position.longitude),
		).toEqual([170, 190]);
		expect(longitudes(aligned.paths[0]?.points ?? [])).toEqual([170, 180, 190]);
	});

	test("moves a path or an area as a whole", (): void => {
		const aligned: Scene = alignLongitudes(
			scene({
				markers: [marker(0, 175)],
				areas: [
					{
						boundary: [
							{ latitude: 1, longitude: -178 },
							{ latitude: 1, longitude: -176 },
							{ latitude: -1, longitude: -177 },
						],
					},
				],
			}),
		);

		expect(longitudes(aligned.areas[0]?.boundary ?? [])).toEqual([
			182, 184, 183,
		]);
		expect(aligned.markers[0]?.position.longitude).toBe(175);
	});

	test("keeps the messages and the popups' text", (): void => {
		const original: Scene = scene({
			markers: [
				{
					kind: "place",
					position: { latitude: 0, longitude: -179 },
					popup: {
						title: "Taveuni",
						lines: [{ label: "Longitude", value: "-179.000000°" }],
					},
				},
				marker(0, 179),
			],
			messages: ["note"],
		});

		const aligned: Scene = alignLongitudes(original);

		expect(aligned.messages).toEqual(["note"]);
		expect(aligned.markers[0]?.popup).toEqual(original.markers[0]?.popup);
	});

	test("leaves a scene without shapes as it is", (): void => {
		const empty: Scene = scene({ messages: ["No places were found."] });

		expect(alignLongitudes(empty)).toBe(empty);
	});
});
