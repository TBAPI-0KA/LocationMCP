use location_client::{
	coordinates::LlhPoint,
	measurements::{
		AreaRequest, DestinationRequest, DestinationResult, DistanceMethod, DistanceRequest,
		DistanceResult,
	},
};
use serde_json::json;

const PARIS: LlhPoint = LlhPoint {
	latitude: 48.8566,
	longitude: 2.3522,
	height: 0.0,
};
const LONDON: LlhPoint = LlhPoint {
	latitude: 51.5074,
	longitude: -0.1278,
	height: 0.0,
};

#[test]
fn a_distance_request_names_its_method() {
	let request = DistanceRequest {
		from: PARIS,
		to: LONDON,
		method: DistanceMethod::Haversine,
	};
	assert_eq!(
		serde_json::to_value(request).unwrap(),
		json!({
			"from": { "latitude": 48.8566, "longitude": 2.3522, "height": 0.0 },
			"to": { "latitude": 51.5074, "longitude": -0.1278, "height": 0.0 },
			"method": "haversine",
		})
	);
	assert_eq!(DistanceMethod::default(), DistanceMethod::Geodesic);
}

#[test]
fn a_distance_result_reads_camel_case_azimuths() {
	let result: DistanceResult = serde_json::from_value(json!({
		"distance": 343_923.1,
		"method": "geodesic",
		"initialAzimuth": 330.5,
		"finalAzimuth": 328.4,
	}))
	.unwrap();
	let expected = DistanceResult {
		distance: 343_923.1,
		method: DistanceMethod::Geodesic,
		initial_azimuth: Some(330.5),
		final_azimuth: Some(328.4),
	};
	assert_eq!(result, expected);
}

#[test]
fn a_distance_result_without_azimuths_writes_none() {
	let result: DistanceResult =
		serde_json::from_value(json!({ "distance": 343_500.0, "method": "chord" })).unwrap();
	assert_eq!(result.initial_azimuth, None);
	assert_eq!(result.final_azimuth, None);
	assert_eq!(
		serde_json::to_value(result).unwrap(),
		json!({ "distance": 343_500.0, "method": "chord" })
	);
}

#[test]
fn a_distance_result_schema_leaves_the_azimuths_optional() {
	let schema = crate::output_schema::<DistanceResult>();
	assert_eq!(schema["required"], json!(["distance", "method"]));
	assert!(
		schema["properties"]["initialAzimuth"].is_object(),
		"{schema}"
	);
	assert!(schema["properties"]["finalAzimuth"].is_object(), "{schema}");
	assert_eq!(
		schema["$defs"]["DistanceMethod"]["enum"],
		json!(["geodesic", "haversine", "chord"])
	);
}

#[test]
fn a_destination_round_trips_its_members() {
	let request = DestinationRequest {
		origin: PARIS,
		azimuth: 45.0,
		distance: 1000.0,
	};
	assert_eq!(
		serde_json::to_value(request).unwrap(),
		json!({
			"origin": { "latitude": 48.8566, "longitude": 2.3522, "height": 0.0 },
			"azimuth": 45.0,
			"distance": 1000.0,
		})
	);
	let result: DestinationResult = serde_json::from_value(json!({
		"point": { "latitude": 48.8630, "longitude": 2.3618, "height": 0.0 },
		"finalAzimuth": 45.007,
	}))
	.unwrap();
	assert_eq!(result.point.latitude.to_bits(), 48.8630_f64.to_bits());
	assert_eq!(result.final_azimuth.to_bits(), 45.007_f64.to_bits());
}

#[test]
fn an_area_request_lists_its_vertices() {
	let request = AreaRequest {
		vertices: vec![PARIS, LONDON, PARIS],
	};
	let body = serde_json::to_value(request).unwrap();
	assert_eq!(body["vertices"].as_array().map(Vec::len), Some(3));
}
