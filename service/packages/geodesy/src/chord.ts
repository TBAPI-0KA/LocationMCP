import type { Ecef } from "./coordinates.ts";

/** The straight-line distance in meters between two ECEF points. */
export function chordDistance(a: Ecef, b: Ecef): number {
	return Math.hypot(b.x - a.x, b.y - a.y, b.z - a.z);
}
