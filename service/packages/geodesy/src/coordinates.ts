/** Geodetic latitude and longitude in degrees and ellipsoidal height in meters, on WGS 84. */
export interface Llh {
	readonly latitude: number;
	readonly longitude: number;
	readonly height: number;
}

/** Earth-centered, Earth-fixed coordinates in meters (EPSG:4978). */
export interface Ecef {
	readonly x: number;
	readonly y: number;
	readonly z: number;
}

/** East, north and up in meters, in the local tangent plane of an LLH origin. */
export interface Enu {
	readonly east: number;
	readonly north: number;
	readonly up: number;
}
