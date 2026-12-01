use location_client::coordinates::{Frame, LlhPoint};
use serde_json::json;

#[test]
fn frames_are_named_in_lowercase() {
	let frames = serde_json::to_value([Frame::Llh, Frame::Ecef, Frame::Enu]).unwrap();
	assert_eq!(frames, json!(["llh", "ecef", "enu"]));
}

#[test]
fn an_llh_point_without_height_reads_as_height_zero() {
	let point: LlhPoint =
		serde_json::from_value(json!({ "latitude": 48.8584, "longitude": 2.2945 })).unwrap();
	let expected = LlhPoint {
		latitude: 48.8584,
		longitude: 2.2945,
		height: 0.0,
	};
	assert_eq!(point, expected);
}

#[test]
fn frames_display_as_the_service_names_them() {
	let names: Vec<String> = [Frame::Llh, Frame::Ecef, Frame::Enu]
		.iter()
		.map(ToString::to_string)
		.collect();
	assert_eq!(names, ["llh", "ecef", "enu"]);
}
