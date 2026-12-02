use std::sync::Arc;

use location_client::{
	conversions::{ConversionRequest, ConversionResult, ConvertedPoint, SourcePoint},
	coordinates::{EcefPoint, EnuPoint, Frame, LlhPoint},
	error::ServiceError,
	measurements::{
		AreaRequest, AreaResult, DestinationRequest, DestinationResult, DistanceMethod,
		DistanceRequest, DistanceResult,
	},
	problems::{ErrorLocation, ProblemDetails, VALIDATION_ERROR, ValidationErrorItem},
	service::{LocationService, MockLocationService},
};
use location_mcp_server::tools::{
	errors::{SERVICE_UNAVAILABLE, UNEXPECTED_RESPONSE},
	geodesy::{convert_coordinates, find_destination, measure_area, measure_distance},
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::failure;
use crate::elicitation::{accepted, answering, not_to_be_asked, without_elicitation};

const ORIGIN: LlhPoint = LlhPoint {
	latitude: 48.8584,
	longitude: 2.2945,
	height: 0.0,
};

const EQUATOR: EcefPoint = EcefPoint {
	x: 6_378_137.0,
	y: 0.0,
	z: 0.0,
};

/// Tool arguments as a client sends them.
fn arguments<T: DeserializeOwned>(value: Value) -> T {
	serde_json::from_value(value).expect("arguments the schema accepts")
}

/// A service that expects no call: any call fails the test.
fn no_service() -> Arc<dyn LocationService> {
	Arc::new(MockLocationService::new())
}

fn converting(expected: ConversionRequest, point: ConvertedPoint) -> Arc<dyn LocationService> {
	let mut service = MockLocationService::new();
	service
		.expect_convert()
		.withf(move |request| *request == expected)
		.times(1)
		.returning(move |_| Ok(ConversionResult { point }));
	Arc::new(service)
}

#[tokio::test]
async fn a_conversion_sends_the_point_in_its_frame_with_height_zero_by_default() {
	let expected = ConversionRequest {
		point: SourcePoint::Llh(LlhPoint {
			latitude: 0.0,
			longitude: 0.0,
			height: 0.0,
		}),
		to: Frame::Ecef,
		origin: None,
	};
	let service = converting(expected, ConvertedPoint::Ecef(EQUATOR));
	let result = convert_coordinates(
		service,
		without_elicitation(),
		arguments(
			json!({ "from": "llh", "to": "ecef", "point": { "latitude": 0, "longitude": 0 } }),
		),
	)
	.await;
	assert_eq!(
		result.expect("a conversion"),
		ConversionResult {
			point: ConvertedPoint::Ecef(EQUATOR)
		}
	);
}

#[tokio::test]
async fn an_enu_conversion_sends_its_origin() {
	let expected = ConversionRequest {
		point: SourcePoint::Enu(EnuPoint {
			east: 0.0,
			north: 0.0,
			up: 0.0,
		}),
		to: Frame::Llh,
		origin: Some(ORIGIN),
	};
	let service = converting(expected, ConvertedPoint::Llh(ORIGIN));
	// The call gives the origin, so the user is not asked.
	let result = convert_coordinates(
		service,
		not_to_be_asked(),
		arguments(json!({
			"from": "enu",
			"to": "llh",
			"point": { "east": 0, "north": 0, "up": 0 },
			"origin": { "latitude": 48.8584, "longitude": 2.2945 },
		})),
	)
	.await;
	assert_eq!(
		result.expect("a conversion"),
		ConversionResult {
			point: ConvertedPoint::Llh(ORIGIN)
		}
	);
}

#[tokio::test]
async fn an_enu_conversion_without_origin_converts_relative_to_the_origin_the_user_gives() {
	let expected = ConversionRequest {
		point: SourcePoint::Llh(LlhPoint {
			latitude: 48.8606,
			longitude: 2.3376,
			height: 0.0,
		}),
		to: Frame::Enu,
		origin: Some(ORIGIN),
	};
	let offsets = EnuPoint {
		east: 3200.0,
		north: 2400.0,
		up: -1.2,
	};
	let service = converting(expected, ConvertedPoint::Enu(offsets));
	let result = convert_coordinates(
		service,
		answering(accepted(
			json!({ "latitude": 48.8584, "longitude": 2.2945 }),
		)),
		arguments(
			json!({ "from": "llh", "to": "enu", "point": { "latitude": 48.8606, "longitude": 2.3376 } }),
		),
	)
	.await;
	assert_eq!(
		result.expect("a conversion"),
		ConversionResult {
			point: ConvertedPoint::Enu(offsets)
		}
	);
}

#[tokio::test]
async fn a_point_that_does_not_match_from_names_the_expected_members() {
	let cases = [
		(
			"ecef",
			json!({ "latitude": 0, "longitude": 0 }),
			"x, y and z",
		),
		("ecef", json!({ "x": 0, "y": 0 }), "x, y and z"),
		(
			"enu",
			json!({ "east": 0, "north": 0, "up": 0, "x": 0 }),
			"east, north and up",
		),
		(
			"llh",
			json!({ "x": 0, "y": 0, "z": 0 }),
			"latitude, longitude and, optionally, height",
		),
	];
	for (from, point, members) in cases {
		// The point is checked first, so the user is not asked for the origin of a call that fails.
		let failure = failure(
			convert_coordinates(
				no_service(),
				not_to_be_asked(),
				arguments(json!({ "from": from, "to": "llh", "point": point })),
			)
			.await,
		);
		assert!(failure.text().starts_with("point: "), "{failure:?}");
		assert!(failure.text().contains(members), "{from}: {failure:?}");
	}
}

#[tokio::test]
async fn an_enu_frame_without_origin_names_origin_to_a_client_that_cannot_be_asked() {
	let cases = [
		json!({ "from": "llh", "to": "enu", "point": { "latitude": 0, "longitude": 0 } }),
		json!({ "from": "enu", "to": "llh", "point": { "east": 0, "north": 0, "up": 0 } }),
	];
	for case in cases {
		let failure = failure(
			convert_coordinates(no_service(), without_elicitation(), arguments(case)).await,
		);
		assert!(failure.text().starts_with("origin: "), "{failure:?}");
	}
}

#[tokio::test]
async fn a_distance_sends_both_points_and_defaults_to_the_geodesic() {
	for (method, expected_method) in [
		(None, DistanceMethod::Geodesic),
		(Some("haversine"), DistanceMethod::Haversine),
	] {
		let expected = DistanceRequest {
			from: ORIGIN,
			to: LlhPoint {
				latitude: 51.5007,
				longitude: -0.1246,
				height: 96.0,
			},
			method: expected_method,
		};
		let mut service = MockLocationService::new();
		service
			.expect_distance()
			.withf(move |request| *request == expected)
			.times(1)
			.returning(|request| {
				Ok(DistanceResult {
					distance: 341_000.0,
					method: request.method,
					initial_azimuth: Some(330.5),
					final_azimuth: Some(328.4),
				})
			});
		let mut call = json!({
			"from": { "latitude": 48.8584, "longitude": 2.2945 },
			"to": { "latitude": 51.5007, "longitude": -0.1246, "height": 96 },
		});
		if let Some(method) = method {
			call["method"] = json!(method);
		}
		let result = measure_distance(Arc::new(service), arguments(call)).await;
		assert_eq!(
			result,
			Ok(DistanceResult {
				distance: 341_000.0,
				method: expected_method,
				initial_azimuth: Some(330.5),
				final_azimuth: Some(328.4),
			})
		);
	}
}

#[tokio::test]
async fn a_destination_sends_its_origin_azimuth_and_distance() {
	let expected = DestinationRequest {
		origin: LlhPoint {
			latitude: 0.0,
			longitude: 0.0,
			height: 0.0,
		},
		azimuth: 0.0,
		distance: 111_319.0,
	};
	let reached = DestinationResult {
		point: LlhPoint {
			latitude: 1.0,
			longitude: 0.0,
			height: 0.0,
		},
		final_azimuth: 0.0,
	};
	let mut service = MockLocationService::new();
	service
		.expect_destination()
		.withf(move |request| *request == expected)
		.times(1)
		.returning(move |_| Ok(reached));
	let result = find_destination(
		Arc::new(service),
		arguments(
			json!({ "origin": { "latitude": 0, "longitude": 0 }, "azimuth": 0, "distance": 111_319 }),
		),
	)
	.await;
	assert_eq!(result, Ok(reached));
}

#[tokio::test]
async fn an_area_sends_its_vertices_in_order() {
	let vertex = |latitude: f64, longitude: f64| LlhPoint {
		latitude,
		longitude,
		height: 0.0,
	};
	let expected = AreaRequest {
		vertices: vec![
			vertex(0.0, 0.0),
			vertex(0.0, 1.0),
			vertex(1.0, 1.0),
			vertex(1.0, 0.0),
		],
	};
	let measured = AreaResult {
		area: 1.2e10,
		perimeter: 443_770.0,
	};
	let mut service = MockLocationService::new();
	service
		.expect_area()
		.withf(move |request| *request == expected)
		.times(1)
		.returning(move |_| Ok(measured));
	let result = measure_area(
		Arc::new(service),
		arguments(json!({ "vertices": [
			{ "latitude": 0, "longitude": 0 },
			{ "latitude": 0, "longitude": 1 },
			{ "latitude": 1, "longitude": 1 },
			{ "latitude": 1, "longitude": 0 },
		] })),
	)
	.await;
	assert_eq!(result, Ok(measured));
}

#[tokio::test]
async fn service_failures_become_the_texts_of_the_error_mapping() {
	let too_few = ServiceError::Problem(ProblemDetails {
		problem_type: VALIDATION_ERROR.to_owned(),
		title: "Validation Error".to_owned(),
		status: 400,
		detail: None,
		errors: vec![ValidationErrorItem {
			detail: "Too small: expected array to have >=3 items".to_owned(),
			location: ErrorLocation::Pointer("#/vertices".to_owned()),
		}],
		job_status: None,
	});
	let cases = [
		(ServiceError::Unavailable, SERVICE_UNAVAILABLE),
		(ServiceError::Timeout, SERVICE_UNAVAILABLE),
		(ServiceError::UnexpectedResponse, UNEXPECTED_RESPONSE),
		(
			too_few,
			"vertices: Too small: expected array to have >=3 items",
		),
	];
	for (error, expected) in cases {
		let mut service = MockLocationService::new();
		service
			.expect_area()
			.times(1)
			.returning(move |_| Err(error.clone()));
		let failure = measure_area(
			Arc::new(service),
			arguments(
				json!({ "vertices": [{ "latitude": 0, "longitude": 0 }, { "latitude": 1, "longitude": 1 }] }),
			),
		)
		.await
		.expect_err("a failure");
		assert_eq!(failure.text(), expected);
	}
}
