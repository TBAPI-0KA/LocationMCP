use location_client::{
	conversions::{BatchConversionRequest, SourcePoints},
	coordinates::{EcefPoint, EnuPoint, Frame, LlhPoint},
};
use location_mcp_server::{
	files::{FileError, FilePoints, MockFileAccess, PointLocation},
	tools::batch::{PreparedBatch, file_request, points_request},
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

const ORIGIN: LlhPoint = LlhPoint {
	latitude: 48.8584,
	longitude: 2.2945,
	height: 0.0,
};

/// Tool arguments as a client sends them.
fn arguments<T: DeserializeOwned>(value: Value) -> T {
	serde_json::from_value(value).expect("arguments the schema accepts")
}

fn origin() -> Value {
	json!({ "latitude": 48.8584, "longitude": 2.2945 })
}

/// File access whose file holds `points`, one per line after the header, read once from `path`.
fn file(path: &'static str, points: SourcePoints) -> MockFileAccess {
	let locations = lines(points.len());
	let mut files = MockFileAccess::new();
	files
		.expect_read_points()
		.withf(move |requested| requested == path)
		.times(1)
		.return_once(move |_| Ok(FilePoints { points, locations }));
	files
}

/// The locations of `count` points, one per line after the header.
fn lines(count: usize) -> Vec<PointLocation> {
	(2..count + 2).map(PointLocation::Line).collect()
}

fn llh_points() -> SourcePoints {
	SourcePoints::Llh(vec![ORIGIN, ORIGIN])
}

fn enu_points() -> SourcePoints {
	SourcePoints::Enu(vec![EnuPoint {
		east: 1.0,
		north: 2.0,
		up: 3.0,
	}])
}

#[test]
fn points_in_the_members_of_from_become_the_job_request() {
	let request = points_request(arguments(json!({
		"from": "ecef",
		"to": "llh",
		"points": [{ "x": 6_378_137, "y": 0, "z": 0 }, { "x": 0, "y": 6_378_137, "z": 0 }],
	})));
	assert_eq!(
		request,
		Ok(BatchConversionRequest {
			points: SourcePoints::Ecef(vec![
				EcefPoint {
					x: 6_378_137.0,
					y: 0.0,
					z: 0.0
				},
				EcefPoint {
					x: 0.0,
					y: 6_378_137.0,
					z: 0.0
				},
			]),
			to: Frame::Llh,
			origin: None,
		})
	);
}

#[test]
fn an_enu_conversion_takes_its_origin() {
	let request = points_request(arguments(json!({
		"from": "llh",
		"to": "enu",
		"points": [{ "latitude": 48.8584, "longitude": 2.2945 }],
		"origin": origin(),
	})))
	.expect("a request");
	assert_eq!(request.origin, Some(ORIGIN));
}

#[test]
fn an_enu_conversion_without_origin_names_origin() {
	for (from, point) in [
		("llh", json!({ "latitude": 1, "longitude": 2 })),
		("enu", json!({ "east": 1, "north": 2, "up": 3 })),
	] {
		let to = if from == "enu" { "llh" } else { "enu" };
		let failure = points_request(arguments(
			json!({ "from": from, "to": to, "points": [point] }),
		))
		.unwrap_err();
		assert!(failure.text().starts_with("origin:"), "{}", failure.text());
	}
}

#[test]
fn an_empty_list_of_points_names_points() {
	let failure = points_request(arguments(
		json!({ "from": "llh", "to": "ecef", "points": [] }),
	))
	.unwrap_err();
	assert!(failure.text().starts_with("points:"), "{}", failure.text());
}

#[test]
fn a_point_without_the_members_of_from_is_named_by_its_index() {
	let failure = points_request(arguments(json!({
		"from": "llh",
		"to": "ecef",
		"points": [{ "latitude": 1, "longitude": 2 }, { "x": 1, "y": 2, "z": 3 }],
	})))
	.unwrap_err();
	assert_eq!(
		failure.text(),
		"points[1]: a point in `llh` has the members latitude, longitude and, optionally, height."
	);
}

#[tokio::test]
async fn the_points_of_a_file_become_the_job_request() {
	let files = file("samples/capitals.csv", llh_points());
	let request = file_request(
		&files,
		arguments(json!({ "path": "samples/capitals.csv", "to": "ecef" })),
	)
	.await;
	assert_eq!(
		request,
		Ok(PreparedBatch {
			request: BatchConversionRequest {
				points: llh_points(),
				to: Frame::Ecef,
				origin: None,
			},
			locations: Some(lines(2)),
		})
	);
}

#[tokio::test]
async fn a_from_that_matches_the_file_is_accepted() {
	let files = file("points.csv", llh_points());
	let request = file_request(
		&files,
		arguments(json!({ "path": "points.csv", "from": "llh", "to": "ecef" })),
	)
	.await;
	assert!(request.is_ok(), "{request:?}");
}

#[tokio::test]
async fn a_from_the_file_contradicts_names_the_declared_frame() {
	let files = file("points.csv", llh_points());
	let failure = file_request(
		&files,
		arguments(json!({ "path": "points.csv", "from": "ecef", "to": "llh" })),
	)
	.await
	.unwrap_err();
	assert_eq!(failure.text(), "from: the file declares `llh`, not `ecef`.");
}

#[tokio::test]
async fn an_enu_frame_named_without_origin_reads_no_file() {
	// The mock has no expectations: reading the file would fail the test.
	let files = MockFileAccess::new();
	for arguments_value in [
		json!({ "path": "points.csv", "to": "enu" }),
		json!({ "path": "points.csv", "from": "enu", "to": "llh" }),
	] {
		let failure = file_request(&files, arguments(arguments_value))
			.await
			.unwrap_err();
		assert!(failure.text().starts_with("origin:"), "{}", failure.text());
	}
}

#[tokio::test]
async fn an_enu_file_without_origin_is_refused_once_parsed() {
	let files = file("offsets.csv", enu_points());
	let failure = file_request(
		&files,
		arguments(json!({ "path": "offsets.csv", "to": "llh" })),
	)
	.await
	.unwrap_err();
	assert!(failure.text().starts_with("origin:"), "{}", failure.text());
}

#[tokio::test]
async fn a_file_in_enu_with_origin_takes_it() {
	let files = file("offsets.csv", enu_points());
	let request = file_request(
		&files,
		arguments(json!({ "path": "offsets.csv", "to": "llh", "origin": origin() })),
	)
	.await
	.expect("a batch")
	.request;
	assert_eq!(request.points, enu_points());
	assert_eq!(request.origin, Some(ORIGIN));
}

#[tokio::test]
async fn a_file_that_cannot_be_read_names_path_and_the_problem() {
	let mut files = MockFileAccess::new();
	files
		.expect_read_points()
		.return_once(|_| Err(FileError::TooManyPoints { max_points: 10 }));
	let failure = file_request(
		&files,
		arguments(json!({ "path": "big.csv", "to": "ecef" })),
	)
	.await
	.unwrap_err();
	assert_eq!(
		failure.text(),
		"path: the file holds more than `max_points`, 10 points."
	);
}
