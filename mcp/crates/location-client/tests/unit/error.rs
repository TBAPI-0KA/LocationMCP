//! Replies become values or errors through `read_reply`, from responses built in memory.

use location_client::{
	error::{ServiceError, read_reply},
	jobs::JobStatus,
	measurements::AreaResult,
	problems::{
		ABOUT_BLANK, ErrorLocation, JOB_FINISHED, ProblemDetails, VALIDATION_ERROR,
		ValidationErrorItem,
	},
};

const PROBLEM_JSON: &str = "application/problem+json";

fn reply(status: u16, content_type: &str, body: &'static str) -> reqwest::Response {
	http::Response::builder()
		.status(status)
		.header("Content-Type", content_type)
		.body(body)
		.unwrap()
		.into()
}

async fn problem_of(status: u16, content_type: &str, body: &'static str) -> ProblemDetails {
	match read_reply::<AreaResult>(reply(status, content_type, body)).await {
		Err(ServiceError::Problem(problem)) => problem,
		other => panic!("expected a problem, got {other:?}"),
	}
}

#[tokio::test]
async fn a_success_reads_as_its_value_whatever_members_it_adds() {
	let body = r#"{"area":1.5,"perimeter":6.0,"unit":"m"}"#;
	let result: AreaResult = read_reply(reply(200, "application/json", body))
		.await
		.unwrap();
	assert_eq!(result.area.to_bits(), 1.5_f64.to_bits());
	assert_eq!(result.perimeter.to_bits(), 6.0_f64.to_bits());
}

#[tokio::test]
async fn a_success_without_content_reads_as_unit() {
	read_reply::<()>(reply(204, "text/plain", ""))
		.await
		.unwrap();
}

#[tokio::test]
async fn a_malformed_success_is_an_unexpected_response_that_hides_the_body() {
	let error = read_reply::<AreaResult>(reply(200, "text/html", "<p>secret page</p>"))
		.await
		.unwrap_err();
	assert_eq!(error, ServiceError::UnexpectedResponse);
	assert!(!error.to_string().contains("secret"), "{error}");
}

#[tokio::test]
async fn a_validation_problem_keeps_its_pointers_and_parameters() {
	let body = r##"{
		"type": "/api/v1/problems/validation-error",
		"title": "Validation Error",
		"status": 400,
		"detail": "The request does not match the expected schema.",
		"errors": [
			{ "detail": "Too big: expected number to be <=90", "pointer": "#/point/latitude" },
			{ "detail": "Too small: expected number to be >=1", "parameter": "limit" }
		]
	}"##;
	let problem = problem_of(400, PROBLEM_JSON, body).await;
	assert_eq!(problem.problem_type, VALIDATION_ERROR);
	assert_eq!(problem.status, 400);
	assert_eq!(
		problem.errors,
		[
			ValidationErrorItem {
				detail: "Too big: expected number to be <=90".to_owned(),
				location: ErrorLocation::Pointer("#/point/latitude".to_owned()),
			},
			ValidationErrorItem {
				detail: "Too small: expected number to be >=1".to_owned(),
				location: ErrorLocation::Parameter("limit".to_owned()),
			},
		]
	);
}

#[tokio::test]
async fn a_not_found_problem_keeps_its_status_and_detail() {
	let body = r#"{"type":"about:blank","title":"Not Found","status":404,"detail":"No place has this id."}"#;
	let problem = problem_of(404, PROBLEM_JSON, body).await;
	assert_eq!(problem.problem_type, ABOUT_BLANK);
	assert_eq!(problem.status, 404);
	assert_eq!(problem.detail.as_deref(), Some("No place has this id."));
	assert_eq!(problem.errors, Vec::new());
}

#[tokio::test]
async fn a_conflict_keeps_its_type_and_job_status() {
	let body = r#"{
		"type": "/api/v1/problems/job-finished",
		"title": "Job Finished",
		"status": 409,
		"detail": "Only a queued or running job can be cancelled.",
		"jobStatus": "completed"
	}"#;
	let problem = problem_of(409, PROBLEM_JSON, body).await;
	assert_eq!(problem.problem_type, JOB_FINISHED);
	assert_eq!(problem.status, 409);
	assert_eq!(problem.job_status, Some(JobStatus::Completed));
}

#[tokio::test]
async fn an_error_reply_without_a_problem_document_becomes_about_blank() {
	let problem = problem_of(502, "text/html", "<h1>Bad gateway</h1>").await;
	let expected = ProblemDetails {
		problem_type: ABOUT_BLANK.to_owned(),
		title: "Bad Gateway".to_owned(),
		status: 502,
		detail: None,
		errors: Vec::new(),
		job_status: None,
	};
	assert_eq!(problem, expected);
}

#[tokio::test]
async fn display_texts_hold_no_url_status_or_body() {
	let body = r#"{"type":"about:blank","title":"Not Found","status":404,"detail":"No place at http://127.0.0.1:43260/api/v1/places/x"}"#;
	let problem = read_reply::<AreaResult>(reply(404, PROBLEM_JSON, body))
		.await
		.unwrap_err();
	for error in [
		problem,
		ServiceError::Unavailable,
		ServiceError::Timeout,
		ServiceError::UnexpectedResponse,
	] {
		let text = error.to_string();
		for leak in ["http", "127.0.0.1", "404", "Not Found", "/api/"] {
			assert!(!text.contains(leak), "{text:?} contains {leak:?}");
		}
	}
}
