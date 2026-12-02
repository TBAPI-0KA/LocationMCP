use location_client::{conversions::SourcePoints, coordinates::LlhPoint};
use location_mcp_server::files::{FileError, PointLocation, geojson::parse};

/// The points of a file, without their locations.
fn points(text: &str) -> Result<SourcePoints, FileError> {
	parse(text).map(|file| file.points)
}

fn invalid(text: &str) -> FileError {
	FileError::Invalid(text.to_owned())
}

fn llh(latitude: f64, longitude: f64, height: f64) -> LlhPoint {
	LlhPoint {
		latitude,
		longitude,
		height,
	}
}

#[test]
fn points_and_multipoints_give_their_positions_in_document_order() {
	let text = r#"{"type":"FeatureCollection","features":[
		{"type":"Feature","properties":{},"geometry":{"type":"Point","coordinates":[2.0,1.0]}},
		{"type":"Feature","properties":{},"geometry":{"type":"Point","coordinates":[4.0,3.0]}},
		{"type":"Feature","properties":{},"geometry":{"type":"MultiPoint","coordinates":[[6.0,5.0],[8.0,7.0]]}}
	]}"#;
	assert_eq!(
		points(text),
		Ok(SourcePoints::Llh(vec![
			llh(1.0, 2.0, 0.0),
			llh(3.0, 4.0, 0.0),
			llh(5.0, 6.0, 0.0),
			llh(7.0, 8.0, 0.0)
		]))
	);
}

#[test]
fn a_third_number_is_the_height() {
	assert_eq!(
		points(r#"{"type":"Point","coordinates":[2.0,1.0,350.5]}"#),
		Ok(SourcePoints::Llh(vec![llh(1.0, 2.0, 350.5)]))
	);
}

#[test]
fn a_bare_geometry_is_accepted() {
	assert_eq!(
		points(r#"{"type":"MultiPoint","coordinates":[[2,1],[4,3]]}"#),
		Ok(SourcePoints::Llh(vec![
			llh(1.0, 2.0, 0.0),
			llh(3.0, 4.0, 0.0)
		]))
	);
}

#[test]
fn a_single_feature_is_accepted() {
	assert_eq!(
		points(
			r#"{"type":"Feature","properties":null,"geometry":{"type":"Point","coordinates":[2,1]}}"#
		),
		Ok(SourcePoints::Llh(vec![llh(1.0, 2.0, 0.0)]))
	);
}

#[test]
fn another_geometry_is_named_with_its_index_and_type() {
	let text = r#"{"type":"FeatureCollection","features":[
		{"type":"Feature","properties":null,"geometry":{"type":"Point","coordinates":[1,2]}},
		{"type":"Feature","properties":null,"geometry":{"type":"Point","coordinates":[3,4]}},
		{"type":"Feature","properties":null,"geometry":{"type":"LineString","coordinates":[[1,2],[3,4]]}}
	]}"#;
	assert_eq!(
		points(text),
		Err(invalid(
			"feature 2 is a `LineString`; only `Point` and `MultiPoint` geometries are converted."
		))
	);
}

#[test]
fn a_feature_without_geometry_is_named_with_its_index() {
	let text = r#"{"type":"FeatureCollection","features":[
		{"type":"Feature","properties":null,"geometry":{"type":"Point","coordinates":[1,2]}},
		{"type":"Feature","properties":null,"geometry":null}
	]}"#;
	assert_eq!(points(text), Err(invalid("feature 1 has no geometry.")));
}

#[test]
fn a_position_needs_two_or_three_numbers() {
	let message =
		"feature 0: a position has 2 or 3 numbers, longitude, latitude and an optional height.";
	assert_eq!(
		points(r#"{"type":"Point","coordinates":[1]}"#),
		Err(invalid("the file is not valid GeoJSON."))
	);
	assert_eq!(
		points(r#"{"type":"Point","coordinates":[1,2,3,4]}"#),
		Err(invalid(message))
	);
}

#[test]
fn invalid_json_names_the_line_without_the_parsers_text() {
	assert_eq!(
		points("{\n\"type\": \"Point\",\n\"coordinates\": [1,\n"),
		Err(invalid("the file is not valid GeoJSON (line 4)."))
	);
}

#[test]
fn an_empty_feature_collection_gives_no_points() {
	assert_eq!(
		points(r#"{"type":"FeatureCollection","features":[]}"#),
		Ok(SourcePoints::Llh(Vec::new()))
	);
}

#[test]
fn points_are_located_by_feature_and_within_a_multipoint_by_position() {
	let text = r#"{"type":"FeatureCollection","features":[
		{"type":"Feature","properties":null,"geometry":{"type":"Point","coordinates":[2.0,1.0]}},
		{"type":"Feature","properties":null,"geometry":{"type":"MultiPoint","coordinates":[[4.0,3.0],[6.0,5.0]]}}
	]}"#;
	assert_eq!(
		parse(text).map(|file| file.locations),
		Ok(vec![
			PointLocation::Feature(0),
			PointLocation::MultiPoint {
				feature: 1,
				point: 0
			},
			PointLocation::MultiPoint {
				feature: 1,
				point: 1
			}
		])
	);
}

#[test]
fn a_bad_position_of_a_multipoint_names_the_feature_and_the_point() {
	let text = r#"{"type":"FeatureCollection","features":[
		{"type":"Feature","properties":null,"geometry":{"type":"Point","coordinates":[2.0,1.0]}},
		{"type":"Feature","properties":null,"geometry":{"type":"MultiPoint","coordinates":[[4.0,3.0],[1,2,3,4]]}}
	]}"#;
	assert_eq!(
		points(text),
		Err(invalid(
			"feature 1, point 1: a position has 2 or 3 numbers, longitude, latitude and an optional height."
		))
	);
}
