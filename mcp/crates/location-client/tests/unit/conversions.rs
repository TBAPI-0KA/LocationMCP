use location_client::{
	conversions::{
		BatchConversionRequest, ConversionRequest, ConversionResult, ConvertedPoint, SourcePoint,
		SourcePoints,
	},
	coordinates::{EcefPoint, EnuPoint, Frame, LlhPoint},
};
use serde_json::json;

const EIFFEL_TOWER: LlhPoint = LlhPoint {
	latitude: 48.8584,
	longitude: 2.2945,
	height: 330.0,
};

#[test]
fn a_conversion_sends_the_frame_of_its_point_as_from() {
	let request = ConversionRequest {
		point: SourcePoint::Llh(EIFFEL_TOWER),
		to: Frame::Ecef,
		origin: None,
	};
	assert_eq!(
		serde_json::to_value(request).unwrap(),
		json!({
			"from": "llh",
			"to": "ecef",
			"point": { "latitude": 48.8584, "longitude": 2.2945, "height": 330.0 },
		})
	);
}

#[test]
fn a_conversion_sends_its_origin_when_set() {
	let request = ConversionRequest {
		point: SourcePoint::Enu(EnuPoint {
			east: 10.0,
			north: -5.0,
			up: 1.5,
		}),
		to: Frame::Llh,
		origin: Some(EIFFEL_TOWER),
	};
	assert_eq!(
		serde_json::to_value(request).unwrap(),
		json!({
			"from": "enu",
			"to": "llh",
			"point": { "east": 10.0, "north": -5.0, "up": 1.5 },
			"origin": { "latitude": 48.8584, "longitude": 2.2945, "height": 330.0 },
		})
	);
}

#[test]
fn a_batch_sends_points_of_one_frame() {
	let request = BatchConversionRequest {
		points: SourcePoints::Ecef(vec![
			EcefPoint {
				x: 1.0,
				y: 2.0,
				z: 3.0,
			},
			EcefPoint {
				x: 4.0,
				y: 5.0,
				z: 6.0,
			},
		]),
		to: Frame::Llh,
		origin: None,
	};
	assert_eq!(
		serde_json::to_value(request).unwrap(),
		json!({
			"from": "ecef",
			"to": "llh",
			"points": [{ "x": 1.0, "y": 2.0, "z": 3.0 }, { "x": 4.0, "y": 5.0, "z": 6.0 }],
		})
	);
}

#[test]
fn converted_points_are_told_apart_by_their_members() {
	let points: Vec<ConvertedPoint> = serde_json::from_value(json!([
		{ "latitude": 48.8584, "longitude": 2.2945, "height": 330.0 },
		{ "x": 1.0, "y": 2.0, "z": 3.0 },
		{ "east": 10.0, "north": -5.0, "up": 1.5 },
	]))
	.unwrap();
	assert_eq!(
		points,
		[
			ConvertedPoint::Llh(EIFFEL_TOWER),
			ConvertedPoint::Ecef(EcefPoint {
				x: 1.0,
				y: 2.0,
				z: 3.0,
			}),
			ConvertedPoint::Enu(EnuPoint {
				east: 10.0,
				north: -5.0,
				up: 1.5,
			}),
		]
	);
}

#[test]
fn a_result_ignores_members_it_does_not_know() {
	let result: ConversionResult = serde_json::from_value(json!({
		"point": { "x": 1.0, "y": 2.0, "z": 3.0, "accuracy": 0.1 },
		"elapsedMs": 2,
	}))
	.unwrap();
	let expected = ConvertedPoint::Ecef(EcefPoint {
		x: 1.0,
		y: 2.0,
		z: 3.0,
	});
	assert_eq!(result.point, expected);
}

#[test]
fn a_result_schema_offers_the_point_of_each_frame() {
	let schema = crate::output_schema::<ConversionResult>();
	assert_eq!(schema["required"], json!(["point"]));
	assert_eq!(
		schema["$defs"]["ConvertedPoint"]["anyOf"],
		json!([
			{ "$ref": "#/$defs/LlhPoint" },
			{ "$ref": "#/$defs/EcefPoint" },
			{ "$ref": "#/$defs/EnuPoint" },
		])
	);
	assert_eq!(
		schema["$defs"]["EnuPoint"]["required"],
		json!(["east", "north", "up"])
	);
}

#[test]
fn a_batch_of_points_tells_its_frame_and_size() {
	let points = SourcePoints::Llh(vec![EIFFEL_TOWER, EIFFEL_TOWER]);
	assert_eq!(
		(points.frame(), points.len(), points.is_empty()),
		(Frame::Llh, 2, false)
	);
	let points = SourcePoints::Ecef(Vec::new());
	assert_eq!(
		(points.frame(), points.len(), points.is_empty()),
		(Frame::Ecef, 0, true)
	);
	let points = SourcePoints::Enu(vec![EnuPoint {
		east: 1.0,
		north: 2.0,
		up: 3.0,
	}]);
	assert_eq!((points.frame(), points.len()), (Frame::Enu, 1));
}
