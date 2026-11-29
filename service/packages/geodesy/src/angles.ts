/** The sine and cosine of one angle, as GeographicLib's `Math.sincosd` returns them. */
export interface SinCos {
	readonly s: number;
	readonly c: number;
}

export const DEGREE: number = Math.PI / 180;

/** The angle of the vector (x, y) in degrees, in [−180, 180]. */
export function atan2d(y: number, x: number): number {
	return Math.atan2(y, x) / DEGREE;
}

/**
 * Maps an angle in [−180, 180] degrees to an azimuth in [0, 360). Zero takes the path of the
 * negative angles, so −0 comes out as 0, and so does a tiny negative angle that rounds to 360.
 */
export function toAzimuth(degrees: number): number {
	const azimuth: number = degrees <= 0 ? degrees + 360 : degrees;
	return azimuth === 360 ? 0 : azimuth;
}
