/** Degrees to six decimals: `48.858370°`. */
export function formatDegrees(degrees: number): string {
	return `${degrees.toFixed(6)}°`;
}

/** Meters to the millimeter, without trailing zeros: `330 m`, `35.25 m`. */
export function formatMeters(meters: number): string {
	return `${String(Number(meters.toFixed(3)))} m`;
}

/** A distance: in meters to the millimeter below 1 km, in kilometers to the meter from there on. */
export function formatDistance(meters: number): string {
	const millimeters: number = Math.round(meters * 1000);
	return millimeters < 1_000_000
		? `${(millimeters / 1000).toFixed(3)} m`
		: `${(Math.round(meters) / 1000).toFixed(3)} km`;
}
