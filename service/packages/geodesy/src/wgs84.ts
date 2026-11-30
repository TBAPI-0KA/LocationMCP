/** An ellipsoid of revolution: a and f define it, the other members derive from them. */
export interface Ellipsoid {
	/** Semi-major axis a, in meters. */
	readonly a: number;
	/** Flattening f. */
	readonly f: number;
	/** Semi-minor axis b = a(1 − f), in meters. */
	readonly b: number;
	/** First eccentricity squared e² = f(2 − f). */
	readonly e2: number;
	/** Mean radius R1 = (2a + b) / 3, in meters. */
	readonly meanRadius: number;
}

const A: number = 6378137;
const F: number = 1 / 298.257223563;
const B: number = A * (1 - F);

export const WGS84: Ellipsoid = {
	a: A,
	f: F,
	b: B,
	e2: F * (2 - F),
	meanRadius: (2 * A + B) / 3,
};
