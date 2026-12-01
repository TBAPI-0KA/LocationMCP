use location_client::{
	error::ServiceError,
	problems::{
		ABOUT_BLANK, ErrorLocation, PLACE_NAME_TAKEN, ProblemDetails, VALIDATION_ERROR,
		ValidationErrorItem,
	},
};
use location_mcp_server::{
	files::PointLocation,
	tools::errors::{SERVICE_UNAVAILABLE, Subject, ToolFailure, UNEXPECTED_RESPONSE},
};
use rmcp::model::CallToolResult;

const ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";

fn problem(problem_type: &str, status: u16, errors: Vec<ValidationErrorItem>) -> ServiceError {
	ServiceError::Problem(ProblemDetails {
		problem_type: problem_type.to_owned(),
		title: "Problem".to_owned(),
		status,
		detail: Some("Internal detail that must not reach the model.".to_owned()),
		errors,
		job_status: None,
	})
}

fn invalid(detail: &str, location: ErrorLocation) -> ValidationErrorItem {
	ValidationErrorItem {
		detail: detail.to_owned(),
		location,
	}
}

fn pointer(pointer: &str) -> ErrorLocation {
	ErrorLocation::Pointer(pointer.to_owned())
}

fn text(error: &ServiceError, subject: Subject<'_>) -> String {
	ToolFailure::service(error, subject).text().to_owned()
}

#[test]
fn a_validation_problem_becomes_one_line_per_argument_path() {
	let error = problem(
		VALIDATION_ERROR,
		400,
		vec![
			invalid(
				"Too big: expected number to be <=90",
				pointer("#/point/latitude"),
			),
			invalid(
				"Too small: expected number to be >=-180",
				pointer("#/vertices/0/longitude"),
			),
			invalid("Invalid input", pointer("#/name")),
			invalid(
				"Too small: expected number to be >=1",
				ErrorLocation::Parameter("limit".to_owned()),
			),
		],
	);
	assert_eq!(
		text(&error, Subject::default()),
		"point.latitude: Too big: expected number to be <=90\n\
		 vertices[0].longitude: Too small: expected number to be >=-180\n\
		 name: Invalid input\n\
		 limit: Too small: expected number to be >=1"
	);
}

#[test]
fn a_pointer_to_the_whole_body_leaves_the_detail_alone() {
	let error = problem(
		VALIDATION_ERROR,
		400,
		vec![invalid("at least one member is required", pointer("#"))],
	);
	assert_eq!(
		text(&error, Subject::default()),
		"at least one member is required"
	);
}

#[test]
fn escaped_member_names_are_unescaped() {
	let error = problem(
		VALIDATION_ERROR,
		400,
		vec![invalid("Unknown member.", pointer("#/tags~1all/a~0b"))],
	);
	assert_eq!(
		text(&error, Subject::default()),
		"tags/all.a~b: Unknown member."
	);
}

#[test]
fn an_unknown_id_names_the_id() {
	let subject = Subject {
		id: Some(ID),
		..Subject::default()
	};
	let error = problem(ABOUT_BLANK, 404, Vec::new());
	assert_eq!(text(&error, subject), format!("No place with id `{ID}`."));
}

#[test]
fn a_taken_name_names_the_name() {
	let subject = Subject {
		id: Some(ID),
		name: Some("Eiffel Tower"),
		..Subject::default()
	};
	let error = problem(PLACE_NAME_TAKEN, 409, Vec::new());
	assert_eq!(
		text(&error, subject),
		"A place named `Eiffel Tower` already exists."
	);
}

#[test]
fn a_404_or_409_without_its_subject_is_unexpected() {
	assert_eq!(
		text(&problem(ABOUT_BLANK, 404, Vec::new()), Subject::default()),
		UNEXPECTED_RESPONSE
	);
	let id_only = Subject {
		id: Some(ID),
		..Subject::default()
	};
	assert_eq!(
		text(&problem(PLACE_NAME_TAKEN, 409, Vec::new()), id_only),
		UNEXPECTED_RESPONSE
	);
}

#[test]
fn an_unreachable_or_slow_service_gets_one_sentence() {
	for error in [ServiceError::Unavailable, ServiceError::Timeout] {
		assert_eq!(text(&error, Subject::default()), SERVICE_UNAVAILABLE);
	}
}

#[test]
fn any_other_failure_is_an_unexpected_response_that_hides_the_detail() {
	for error in [
		ServiceError::UnexpectedResponse,
		problem(ABOUT_BLANK, 500, Vec::new()),
		problem(VALIDATION_ERROR, 400, Vec::new()),
	] {
		let text = text(&error, Subject::default());
		assert_eq!(text, UNEXPECTED_RESPONSE);
		assert!(!text.contains("Internal detail"), "{text}");
	}
}

#[test]
fn a_failure_is_an_error_result_holding_its_text() {
	let result = CallToolResult::from(ToolFailure::new("origin: required"));
	assert_eq!(result.is_error, Some(true));
	assert_eq!(result.structured_content, None);
	let texts: Vec<&str> = result
		.content
		.iter()
		.map(|block| block.as_text().expect("text").text.as_str())
		.collect();
	assert_eq!(texts, ["origin: required"]);
}

#[test]
fn a_point_of_a_file_is_named_by_path_and_its_place_in_the_file() {
	let file = [
		PointLocation::Line(2),
		PointLocation::Feature(3),
		PointLocation::MultiPoint {
			feature: 4,
			point: 1,
		},
	];
	let subject = Subject {
		file: Some(&file),
		..Subject::default()
	};
	let error = problem(
		VALIDATION_ERROR,
		400,
		vec![
			invalid(
				"Too big: expected number to be <=90",
				pointer("#/points/0/latitude"),
			),
			invalid(
				"Too small: expected number to be >=-180",
				pointer("#/points/2/longitude"),
			),
			invalid("Invalid input", pointer("#/points/1")),
			invalid(
				"Too big: expected array to have <=2 items",
				pointer("#/points"),
			),
			invalid(
				"Too big: expected number to be <=90",
				pointer("#/origin/latitude"),
			),
		],
	);
	assert_eq!(
		text(&error, subject),
		"path: line 2: `latitude`: Too big: expected number to be <=90\n\
		 path: feature 4, point 1: `longitude`: Too small: expected number to be >=-180\n\
		 path: feature 3: Invalid input\n\
		 path: Too big: expected array to have <=2 items\n\
		 origin.latitude: Too big: expected number to be <=90"
	);
}

#[test]
fn points_given_in_the_call_are_named_by_their_index() {
	let error = problem(
		VALIDATION_ERROR,
		400,
		vec![invalid(
			"Too big: expected number to be <=90",
			pointer("#/points/5/latitude"),
		)],
	);
	assert_eq!(
		text(&error, Subject::default()),
		"points[5].latitude: Too big: expected number to be <=90"
	);
}
