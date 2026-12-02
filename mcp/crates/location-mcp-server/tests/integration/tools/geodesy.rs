//! Conversion and measurement tools through a client of each era.

use std::sync::Arc;

use location_client::{
	conversions::{ConversionResult, ConvertedPoint},
	coordinates::{EcefPoint, LlhPoint},
	error::ServiceError,
	measurements::{
		AreaResult, DestinationResult, DistanceMethod, DistanceRequest, DistanceResult,
	},
	problems::{ErrorLocation, ProblemDetails, VALIDATION_ERROR, ValidationErrorItem},
	service::MockLocationService,
};
use serde_json::json;

use crate::support::{ERAS, call, connect, connect_without_service, error_text, structured};

#[tokio::test]
async fn each_tool_answers_with_structured_content_in_both_eras() {
	let mut service = MockLocationService::new();
	service.expect_convert().returning(|_| {
		Ok(ConversionResult {
			point: ConvertedPoint::Ecef(EcefPoint {
				x: 6_378_137.0,
				y: 0.0,
				z: 0.0,
			}),
		})
	});
	service.expect_distance().returning(|request| {
		Ok(DistanceResult {
			distance: 343_923.1,
			method: request.method,
			initial_azimuth: Some(330.5),
			final_azimuth: None,
		})
	});
	service.expect_destination().returning(|_| {
		Ok(DestinationResult {
			point: LlhPoint {
				latitude: 1.0,
				longitude: 0.0,
				height: 0.0,
			},
			final_azimuth: 0.0,
		})
	});
	service.expect_area().returning(|_| {
		Ok(AreaResult {
			area: 1.2e10,
			perimeter: 444_000.0,
		})
	});
	let service = Arc::new(service);
	let origin = json!({ "latitude": 0, "longitude": 0 });
	let cases = [
		(
			"convert_coordinates",
			json!({ "from": "llh", "to": "ecef", "point": origin }),
			json!({ "point": { "x": 6_378_137.0, "y": 0.0, "z": 0.0 } }),
		),
		(
			"measure_distance",
			json!({ "from": origin, "to": { "latitude": 51.5007, "longitude": -0.1246 } }),
			json!({ "distance": 343_923.1, "method": "geodesic", "initialAzimuth": 330.5 }),
		),
		(
			"find_destination",
			json!({ "origin": origin, "azimuth": 0, "distance": 111_319 }),
			json!({ "point": { "latitude": 1.0, "longitude": 0.0, "height": 0.0 }, "finalAzimuth": 0.0 }),
		),
		(
			"measure_area",
			json!({ "vertices": [origin, { "latitude": 1, "longitude": 0 }, { "latitude": 1, "longitude": 1 }] }),
			json!({ "area": 1.2e10, "perimeter": 444_000.0 }),
		),
	];
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		for (name, arguments, expected) in &cases {
			let result = call(&client, name, arguments.clone()).await;
			assert_eq!(structured(&result), expected, "{era:?} {name}");
		}
	}
}

#[tokio::test]
async fn a_conversion_names_what_its_point_and_origin_lack_without_calling_the_service() {
	for era in ERAS {
		let client = connect_without_service(era).await;
		let mismatch = call(
			&client,
			"convert_coordinates",
			json!({ "from": "ecef", "to": "llh", "point": { "latitude": 0, "longitude": 0 } }),
		)
		.await;
		let text = error_text(&mismatch);
		assert!(text.contains("x, y and z"), "{era:?}: {text}");

		let no_origin = call(
			&client,
			"convert_coordinates",
			json!({ "from": "llh", "to": "enu", "point": { "latitude": 0, "longitude": 0 } }),
		)
		.await;
		let text = error_text(&no_origin);
		assert!(text.starts_with("origin"), "{era:?}: {text}");
	}
}

#[tokio::test]
async fn a_rejected_argument_comes_back_as_a_line_naming_its_path() {
	let mut service = MockLocationService::new();
	service.expect_convert().returning(|_| {
		Err(ServiceError::Problem(ProblemDetails {
			problem_type: VALIDATION_ERROR.to_owned(),
			title: "Validation Error".to_owned(),
			status: 400,
			detail: Some("The request does not match the expected schema.".to_owned()),
			errors: vec![ValidationErrorItem {
				detail: "Too big: expected number to be <=90".to_owned(),
				location: ErrorLocation::Pointer("#/point/latitude".to_owned()),
			}],
			job_status: None,
		}))
	});
	let service = Arc::new(service);
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		let result = call(
			&client,
			"convert_coordinates",
			json!({ "from": "llh", "to": "ecef", "point": { "latitude": 91, "longitude": 0 } }),
		)
		.await;
		assert_eq!(
			error_text(&result),
			"point.latitude: Too big: expected number to be <=90",
			"{era:?}"
		);
	}
}

#[tokio::test]
async fn a_distance_defaults_to_the_geodesic_with_heights_of_zero() {
	let expected = DistanceRequest {
		from: LlhPoint {
			latitude: 0.0,
			longitude: 0.0,
			height: 0.0,
		},
		to: LlhPoint {
			latitude: 0.0,
			longitude: 1.0,
			height: 0.0,
		},
		method: DistanceMethod::Geodesic,
	};
	let mut service = MockLocationService::new();
	service
		.expect_distance()
		.withf(move |request| *request == expected)
		.returning(|request| {
			Ok(DistanceResult {
				distance: 1.0,
				method: request.method,
				initial_azimuth: None,
				final_azimuth: None,
			})
		});
	let client = connect(Arc::new(service), ERAS[0]).await;
	let result = call(
		&client,
		"measure_distance",
		json!({ "from": { "latitude": 0, "longitude": 0 }, "to": { "latitude": 0, "longitude": 1 } }),
	)
	.await;
	assert_eq!(structured(&result)["method"], "geodesic");
}
