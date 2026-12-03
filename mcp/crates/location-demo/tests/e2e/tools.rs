//! The tools of each era, the results of the geodesy tools, and an invalid argument.

use serde_json::json;

use crate::support::{Host, TOOLS, assert_near};

/// The equatorial radius of WGS 84, in meters.
const EQUATORIAL_RADIUS: f64 = 6_378_137.0;

targets!(scenario: stdio_2026_07_28, stdio_2025_11_25, http_2026_07_28, http_2025_11_25);

async fn scenario(host: &Host) {
	listing(host).await;
	results(host).await;
	let refused = host
		.call(
			"measure_distance",
			&json!({
				"from": { "latitude": 91, "longitude": 2.2945 },
				"to": { "latitude": 51.5007, "longitude": -0.1246 },
			}),
		)
		.await
		.failed();
	assert!(
		refused
			.own()
			.first()
			.is_some_and(|line| line.starts_with("Error: from.latitude: ")),
		"{}",
		refused.text()
	);
}

async fn listing(host: &Host) {
	let listed = host.run("tools").await.succeeded();
	let mut names: Vec<&str> = listed
		.own()
		.iter()
		.filter_map(|line| line.split_whitespace().next())
		.collect();
	names.sort_unstable();
	let mut expected = TOOLS.to_vec();
	if host.target.legacy() {
		expected.push("describe_place");
		expected.sort_unstable();
	}
	assert_eq!(names, expected, "{}", listed.text());
}

async fn results(host: &Host) {
	let converted = host
		.call(
			"convert_coordinates",
			&json!({ "from": "llh", "to": "ecef", "point": { "latitude": 0, "longitude": 90, "height": 100 } }),
		)
		.await
		.succeeded()
		.json();
	assert_near(&converted["point"]["x"], 0.0, 1e-3);
	assert_near(&converted["point"]["y"], EQUATORIAL_RADIUS + 100.0, 1e-3);
	assert_near(&converted["point"]["z"], 0.0, 1e-3);

	let measured = host
		.call(
			"measure_distance",
			&json!({
				"from": { "latitude": 48.8584, "longitude": 2.2945 },
				"to": { "latitude": 51.5007, "longitude": -0.1246 },
			}),
		)
		.await
		.succeeded()
		.json();
	assert_eq!(measured["method"], "geodesic");
	assert_near(&measured["distance"], 340_894.816, 1e-3);
	assert_near(&measured["initialAzimuth"], 330.4718, 1e-4);

	// One degree east along the equator, a geodesic: the radius times one degree in radians.
	let destination = host
		.call(
			"find_destination",
			&json!({
				"origin": { "latitude": 0, "longitude": 0 },
				"azimuth": 90,
				"distance": EQUATORIAL_RADIUS.to_radians(),
			}),
		)
		.await
		.succeeded()
		.json();
	assert_near(&destination["point"]["latitude"], 0.0, 1e-9);
	assert_near(&destination["point"]["longitude"], 1.0, 1e-9);
	assert_near(&destination["finalAzimuth"], 90.0, 1e-9);

	let area = host
		.call(
			"measure_area",
			&json!({ "vertices": [
				{ "latitude": 0, "longitude": 0 },
				{ "latitude": 0, "longitude": 1 },
				{ "latitude": 1, "longitude": 0 },
			] }),
		)
		.await
		.succeeded()
		.json();
	assert_near(&area["area"], 6_154_854_786.721, 1e-2);
	assert_near(&area["perimeter"], 378_793.448, 1e-3);
}
