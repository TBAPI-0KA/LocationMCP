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

/** An area: in square meters to the millimeter-square below 1 km², in square kilometers from there on. */
export function formatArea(squareMeters: number): string {
	const thousandths: number = Math.round(squareMeters * 1000);
	return thousandths < 1_000_000_000
		? `${(thousandths / 1000).toFixed(3)} m²`
		: `${(squareMeters / 1_000_000).toFixed(3)} km²`;
}
