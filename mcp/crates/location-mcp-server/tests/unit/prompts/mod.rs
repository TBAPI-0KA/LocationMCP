mod completion;
mod messages;

use std::sync::Arc;

use location_client::{
	error::ServiceError,
	places::Place,
	problems::{ABOUT_BLANK, ProblemDetails, VALIDATION_ERROR},
	service::{LocationService, MockLocationService},
};
use location_mcp_server::{
	prompts::{compare_places, convert_file, explore_place, router},
	tools::errors::{SERVICE_UNAVAILABLE, UNEXPECTED_RESPONSE},
};
use rmcp::model::{ErrorCode, GetPromptResult, JsonObject};
use serde_json::{Value, json};

const FROM_ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";
const TO_ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91";
const UNKNOWN_ID: &str = "0197f3a2-6c1e-7b52-9d4a-000000000000";

fn place(id: &str, name: &str) -> Place {
	Place {
		id: id.to_owned(),
		name: name.to_owned(),
		description: None,
		latitude: 48.8606,
		longitude: 2.3376,
		height: 0.0,
		tags: Vec::new(),
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:53.589Z".to_owned(),
	}
}

fn arguments(value: &Value) -> JsonObject {
	value.as_object().expect("an object").clone()
}

fn problem(problem_type: &str, status: u16) -> ServiceError {
	ServiceError::Problem(ProblemDetails {
		problem_type: problem_type.to_owned(),
		title: "Problem".to_owned(),
		status,
		detail: None,
		errors: Vec::new(),
		job_status: None,
	})
}

/// A service that knows the places `FROM_ID` and `TO_ID`.
fn service_with_places() -> MockLocationService {
	let mut service = MockLocationService::new();
	service.expect_get_place().returning(|id| match id {
		FROM_ID => Ok(place(FROM_ID, "Louvre")),
		TO_ID => Ok(place(TO_ID, "Big Ben")),
		_ => Err(problem(ABOUT_BLANK, 404)),
	});
	service
}

/// The text of the last message, the request that follows any embedded places.
fn request_text(result: &GetPromptResult) -> &str {
	let last = result.messages.last().expect("a message");
	&last.content.as_text().expect("a text message").text
}

#[test]
fn three_prompts_are_listed_with_their_arguments() {
	let service: Arc<dyn LocationService> = Arc::new(MockLocationService::new());
	let prompts = router(&service).list_all();
	let listed: Vec<_> = prompts
		.iter()
		.map(|prompt| {
			let arguments = prompt.arguments.as_deref().unwrap_or_default();
			let names = arguments
				.iter()
				.map(|argument| (argument.name.as_str(), argument.required))
				.collect();
			(prompt.name.as_str(), names)
		})
		.collect();
	assert_eq!(
		listed,
		[
			(
				"compare-places",
				vec![("from", Some(true)), ("to", Some(true))]
			),
			(
				"convert-file",
				vec![("path", Some(true)), ("to", Some(true))]
			),
			(
				"explore-place",
				vec![("place", Some(true)), ("radius", Some(false))]
			),
		]
	);
	assert!(
		prompts
			.iter()
			.all(|prompt| prompt.title.is_some() && prompt.description.is_some())
	);
}

#[test]
fn convert_file_names_the_tool_the_path_and_the_frame() {
	let result = convert_file(&arguments(&json!({
		"path": "samples/capitals.csv",
		"to": "ecef",
	})))
	.expect("a prompt");
	assert_eq!(result.messages.len(), 1);
	let text = request_text(&result);
	for expected in ["convert_file", "samples/capitals.csv", "ecef"] {
		assert!(text.contains(expected), "{expected}: {text}");
	}
}

#[test]
fn convert_file_accepts_each_frame_and_nothing_else() {
	for frame in ["llh", "ecef", "enu"] {
		convert_file(&arguments(&json!({ "path": "a.csv", "to": frame }))).expect(frame);
	}
	for frame in ["utm", "ECEF", "", " ecef"] {
		let error = convert_file(&arguments(&json!({ "path": "a.csv", "to": frame })))
			.expect_err("not a frame");
		assert_eq!(error.code, ErrorCode::INVALID_PARAMS, "{frame}");
		assert!(error.message.contains("`to`"), "{}", error.message);
	}
}

#[test]
fn a_missing_or_non_string_argument_is_invalid_params_naming_it() {
	let cases = [
		(json!({ "to": "ecef" }), "`path`"),
		(json!({ "path": "a.csv" }), "`to`"),
		(json!({ "path": 7, "to": "ecef" }), "`path`"),
		(json!({}), "`path`"),
	];
	for (given, name) in cases {
		let error = convert_file(&arguments(&given)).expect_err("invalid");
		assert_eq!(error.code, ErrorCode::INVALID_PARAMS, "{given}");
		assert!(error.message.contains(name), "{given}: {}", error.message);
	}
}

#[tokio::test]
async fn explore_place_reads_the_place_and_defaults_the_radius_to_ten_kilometers() {
	let service = service_with_places();
	let result = explore_place(&service, &arguments(&json!({ "place": FROM_ID })))
		.await
		.expect("a prompt");
	assert_eq!(result.messages.len(), 2);
	assert!(request_text(&result).contains("10000 meters"));
}

#[tokio::test]
async fn explore_place_names_the_given_radius() {
	let service = service_with_places();
	for radius in ["5000", "21000000"] {
		let result = explore_place(
			&service,
			&arguments(&json!({ "place": FROM_ID, "radius": radius })),
		)
		.await
		.expect("a prompt");
		assert!(
			request_text(&result).contains(&format!("{radius} meters")),
			"{radius}"
		);
	}
}

#[tokio::test]
async fn a_radius_that_is_no_number_in_range_is_invalid_params_before_the_service_is_asked() {
	// The mock has no expectations: a call to the service would fail the test.
	let service = MockLocationService::new();
	for radius in ["far", "0", "-5", "21000001", "NaN", "inf", ""] {
		let error = explore_place(
			&service,
			&arguments(&json!({ "place": FROM_ID, "radius": radius })),
		)
		.await
		.expect_err("an invalid radius");
		assert_eq!(error.code, ErrorCode::INVALID_PARAMS, "{radius}");
		assert!(error.message.contains("`radius`"), "{}", error.message);
	}
}

#[tokio::test]
async fn an_unknown_place_is_invalid_params_naming_the_argument() {
	let mut service = MockLocationService::new();
	service
		.expect_get_place()
		.returning(|_| Err(problem(VALIDATION_ERROR, 400)));
	let error = explore_place(&service, &arguments(&json!({ "place": "Louvre" })))
		.await
		.expect_err("unknown place");
	assert_eq!(error.code, ErrorCode::INVALID_PARAMS);
	assert!(error.message.contains("`place`"), "{}", error.message);
	assert!(error.message.contains("Louvre"), "{}", error.message);

	let service = service_with_places();
	let error = explore_place(&service, &arguments(&json!({ "place": UNKNOWN_ID })))
		.await
		.expect_err("unknown place");
	assert_eq!(error.code, ErrorCode::INVALID_PARAMS);
	assert!(error.message.contains("`place`"), "{}", error.message);
}

#[tokio::test]
async fn explore_place_requires_the_place() {
	let service = MockLocationService::new();
	let error = explore_place(&service, &arguments(&json!({ "radius": "5000" })))
		.await
		.expect_err("a missing place");
	assert_eq!(error.code, ErrorCode::INVALID_PARAMS);
	assert!(error.message.contains("`place`"), "{}", error.message);
}

#[tokio::test]
async fn compare_places_embeds_both_places() {
	let service = service_with_places();
	let result = compare_places(
		&service,
		&arguments(&json!({ "from": FROM_ID, "to": TO_ID })),
	)
	.await
	.expect("a prompt");
	assert_eq!(result.messages.len(), 3);
	let text = request_text(&result);
	assert!(
		text.contains("`Louvre`") && text.contains("`Big Ben`"),
		"{text}"
	);
}

#[tokio::test]
async fn compare_places_names_the_argument_at_fault() {
	let service = service_with_places();
	let cases = [
		(json!({ "from": UNKNOWN_ID, "to": TO_ID }), "`from`"),
		(json!({ "from": FROM_ID, "to": UNKNOWN_ID }), "`to`"),
		(json!({ "from": FROM_ID }), "`to`"),
		(json!({ "to": TO_ID }), "`from`"),
	];
	for (given, name) in cases {
		let error = compare_places(&service, &arguments(&given))
			.await
			.expect_err("invalid");
		assert_eq!(error.code, ErrorCode::INVALID_PARAMS, "{given}");
		assert!(error.message.contains(name), "{given}: {}", error.message);
	}
}

#[tokio::test]
async fn a_failing_service_is_an_internal_error_with_a_fixed_sentence() {
	let cases = [
		(ServiceError::Unavailable, SERVICE_UNAVAILABLE),
		(ServiceError::Timeout, SERVICE_UNAVAILABLE),
		(ServiceError::UnexpectedResponse, UNEXPECTED_RESPONSE),
		(problem(ABOUT_BLANK, 500), UNEXPECTED_RESPONSE),
	];
	for (failure, expected) in cases {
		let mut service = MockLocationService::new();
		service
			.expect_get_place()
			.returning(move |_| Err(failure.clone()));
		let error = compare_places(
			&service,
			&arguments(&json!({ "from": FROM_ID, "to": TO_ID })),
		)
		.await
		.expect_err("the service fails");
		assert_eq!(error.code, ErrorCode::INTERNAL_ERROR);
		assert_eq!(error.message, expected);
		assert_eq!(error.data, None);
	}
}
