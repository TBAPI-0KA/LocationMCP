mod completion;
mod uri;

use location_client::{
	conversions::ConvertedPoint,
	coordinates::{EcefPoint, Frame},
	error::ServiceError,
	jobs::{Job, JobResult, JobStatus},
	places::{Place, PlaceList},
	problems::{
		ABOUT_BLANK, ErrorLocation, JOB_NOT_COMPLETED, ProblemDetails, VALIDATION_ERROR,
		ValidationErrorItem,
	},
	service::MockLocationService,
};
use location_mcp_server::{
	resources::{
		INVALID_CURSOR, JSON_MIME_TYPE, PAGE_SIZE, list, place_link, place_resource, read,
		templates,
	},
	tools::errors::{SERVICE_UNAVAILABLE, UNEXPECTED_RESPONSE},
};
use rmcp::model::{ErrorCode, ResourceContents};
use serde_json::{Value, json};

const PLACE_ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";
const JOB_ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91";

fn louvre() -> Place {
	Place {
		id: PLACE_ID.to_owned(),
		name: "Louvre".to_owned(),
		description: Some("Art museum".to_owned()),
		latitude: 48.8606,
		longitude: 2.3376,
		height: 35.0,
		tags: vec!["museum".to_owned()],
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-15T10:00:00.000Z".to_owned(),
	}
}

fn job(status: JobStatus) -> Job {
	Job {
		id: JOB_ID.to_owned(),
		status,
		from: Frame::Llh,
		to: Frame::Ecef,
		origin: None,
		total: 10,
		processed: 4,
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:54.000Z".to_owned(),
		started_at: Some("2026-03-14T09:26:53.600Z".to_owned()),
		finished_at: None,
		error: None,
	}
}

fn problem(problem_type: &str, status: u16) -> ProblemDetails {
	ProblemDetails {
		problem_type: problem_type.to_owned(),
		title: "Problem".to_owned(),
		status,
		detail: None,
		errors: Vec::new(),
		job_status: None,
	}
}

/// The only content of a read, as its URI, MIME type and parsed text.
fn json_content(contents: &[ResourceContents]) -> (&str, Option<&str>, Value) {
	let [
		ResourceContents::TextResourceContents {
			uri,
			mime_type,
			text,
			..
		},
	] = contents
	else {
		panic!("expected one text content, got {contents:?}");
	};
	let value = serde_json::from_str(text).expect("the text is JSON");
	(uri, mime_type.as_deref(), value)
}

#[test]
fn three_json_templates_are_listed() {
	let templates = templates();
	let listed: Vec<(&str, &str)> = templates
		.iter()
		.map(|template| (template.uri_template.as_str(), template.name.as_str()))
		.collect();
	assert_eq!(
		listed,
		[
			("location://places/{id}", "place"),
			("location://jobs/{id}", "job"),
			("location://jobs/{id}/result", "job_result"),
		]
	);
	for template in &templates {
		assert_eq!(template.mime_type.as_deref(), Some(JSON_MIME_TYPE));
		assert!(template.title.is_some() && template.description.is_some());
	}
}

#[test]
fn a_listed_place_has_its_name_description_and_update_time() {
	let resource = place_resource(&louvre());
	assert_eq!(resource.uri, format!("location://places/{PLACE_ID}"));
	assert_eq!(resource.name, "Louvre");
	assert_eq!(resource.title.as_deref(), Some("Louvre"));
	assert_eq!(resource.description.as_deref(), Some("Art museum"));
	assert_eq!(resource.mime_type.as_deref(), Some(JSON_MIME_TYPE));
	let annotations = resource.annotations.expect("annotations");
	assert_eq!(
		annotations.last_modified.as_deref(),
		Some("2026-03-15T10:00:00.000Z")
	);
}

#[test]
fn a_place_without_a_description_is_described_by_its_coordinates() {
	let cases = [
		(
			(48.8584, 2.2945, 0.0),
			"48.8584 degrees north, 2.2945 degrees east, 0 m height",
		),
		(
			(-33.8568, 151.2153, 4.5),
			"33.8568 degrees south, 151.2153 degrees east, 4.5 m height",
		),
		(
			(51.5007, -0.1246, -2.0),
			"51.5007 degrees north, 0.1246 degrees west, -2 m height",
		),
	];
	for ((latitude, longitude, height), expected) in cases {
		let place = Place {
			description: None,
			latitude,
			longitude,
			height,
			..louvre()
		};
		assert_eq!(place_link(&place).description.as_deref(), Some(expected));
	}
}

#[test]
fn a_link_carries_the_uri_name_mime_type_and_description_only() {
	let link = place_link(&louvre());
	assert_eq!(link.uri, format!("location://places/{PLACE_ID}"));
	assert_eq!(link.name, "Louvre");
	assert_eq!(link.description.as_deref(), Some("Art museum"));
	assert_eq!(link.mime_type.as_deref(), Some(JSON_MIME_TYPE));
	assert_eq!(link.title, None);
	assert_eq!(link.annotations, None);
}

#[tokio::test]
async fn a_listing_asks_for_fifty_places_and_passes_the_cursors_through() {
	let mut service = MockLocationService::new();
	service
		.expect_list_places()
		.withf(|limit, cursor| *limit == PAGE_SIZE && cursor.as_deref() == Some("MDE5N2YzYTI"))
		.times(1)
		.returning(|_, _| {
			Ok(PlaceList {
				items: vec![louvre()],
				next_cursor: Some("MDE5N2YzYTItNmMxZQ".to_owned()),
			})
		});
	let page = list(&service, Some("MDE5N2YzYTI".to_owned()))
		.await
		.expect("a page");
	assert_eq!(page.resources, [place_resource(&louvre())]);
	assert_eq!(page.next_cursor.as_deref(), Some("MDE5N2YzYTItNmMxZQ"));
}

#[tokio::test]
async fn a_cursor_the_service_rejects_is_invalid_params() {
	let mut service = MockLocationService::new();
	service.expect_list_places().times(1).returning(|_, _| {
		let mut rejection = problem(VALIDATION_ERROR, 400);
		rejection.errors = vec![ValidationErrorItem {
			detail: "Invalid cursor".to_owned(),
			location: ErrorLocation::Parameter("cursor".to_owned()),
		}];
		Err(ServiceError::Problem(rejection))
	});
	let error = list(&service, Some("bogus".to_owned()))
		.await
		.expect_err("an invalid cursor");
	assert_eq!(error.code, ErrorCode::INVALID_PARAMS);
	assert_eq!(error.message, INVALID_CURSOR);
}

#[tokio::test]
async fn failures_of_the_service_are_internal_errors_with_fixed_sentences() {
	let cases = [
		(ServiceError::Unavailable, SERVICE_UNAVAILABLE),
		(ServiceError::Timeout, SERVICE_UNAVAILABLE),
		(ServiceError::UnexpectedResponse, UNEXPECTED_RESPONSE),
		(
			ServiceError::Problem(problem(ABOUT_BLANK, 500)),
			UNEXPECTED_RESPONSE,
		),
	];
	for (failure, expected) in cases {
		let mut service = MockLocationService::new();
		let listing_failure = failure.clone();
		service
			.expect_list_places()
			.returning(move |_, _| Err(listing_failure.clone()));
		service
			.expect_get_place()
			.returning(move |_| Err(failure.clone()));
		let listing = list(&service, None).await.expect_err("a failed listing");
		let reading = read(&service, &format!("location://places/{PLACE_ID}"))
			.await
			.expect_err("a failed read");
		for error in [listing, reading] {
			assert_eq!(error.code, ErrorCode::INTERNAL_ERROR);
			assert_eq!(error.message, expected);
			assert_eq!(error.data, None);
		}
	}
}

#[tokio::test]
async fn a_read_answers_the_place_the_job_or_the_result_as_json() {
	let points = JobResult {
		points: vec![ConvertedPoint::Ecef(EcefPoint {
			x: 4_200_000.0,
			y: 168_000.0,
			z: 4_780_000.0,
		})],
	};
	let answer = points.clone();
	let mut service = MockLocationService::new();
	service
		.expect_get_place()
		.withf(|id| id == PLACE_ID)
		.returning(|_| Ok(louvre()));
	service
		.expect_get_job()
		.withf(|id| id == JOB_ID)
		.returning(|_| Ok(job(JobStatus::Running)));
	service
		.expect_job_result()
		.withf(|id| id == JOB_ID)
		.returning(move |_| Ok(answer.clone()));
	let cases = [
		(
			format!("location://places/{PLACE_ID}"),
			serde_json::to_value(louvre()).unwrap(),
		),
		(
			format!("location://jobs/{JOB_ID}"),
			serde_json::to_value(job(JobStatus::Running)).unwrap(),
		),
		(
			format!("location://jobs/{JOB_ID}/result"),
			serde_json::to_value(&points).unwrap(),
		),
	];
	for (uri, expected) in cases {
		let result = read(&service, &uri).await.expect("a resource");
		let (content_uri, mime_type, value) = json_content(&result.contents);
		assert_eq!(content_uri, uri);
		assert_eq!(mime_type, Some(JSON_MIME_TYPE));
		assert_eq!(value, expected, "{uri}");
	}
	let job = read(&service, &format!("location://jobs/{JOB_ID}"))
		.await
		.expect("a job");
	let (_, _, value) = json_content(&job.contents);
	assert_eq!(value["status"], "running");
	assert_eq!(
		(value["processed"].clone(), value["total"].clone()),
		(json!(4), json!(10))
	);
}

#[tokio::test]
async fn an_unknown_id_or_a_malformed_uri_is_not_found_with_the_uri() {
	let mut service = MockLocationService::new();
	service
		.expect_get_place()
		.returning(|_| Err(ServiceError::Problem(problem(ABOUT_BLANK, 404))));
	service
		.expect_get_job()
		.returning(|_| Err(ServiceError::Problem(problem(VALIDATION_ERROR, 400))));
	service
		.expect_job_result()
		.returning(|_| Err(ServiceError::Problem(problem(ABOUT_BLANK, 404))));
	let cases = [
		(format!("location://places/{PLACE_ID}"), "No place with id"),
		(format!("location://jobs/{JOB_ID}"), "No job with id"),
		(format!("location://jobs/{JOB_ID}/result"), "No job with id"),
		("location://nowhere/1".to_owned(), "location://places/{id}"),
	];
	for (uri, message) in cases {
		let error = read(&service, &uri).await.expect_err("not found");
		assert_eq!(error.code, ErrorCode::RESOURCE_NOT_FOUND, "{uri}");
		assert_eq!(error.data, Some(json!({ "uri": uri })));
		assert!(error.message.contains(message), "{}", error.message);
	}
}

#[tokio::test]
async fn the_result_of_an_unfinished_job_is_invalid_params_naming_its_status() {
	let mut service = MockLocationService::new();
	service.expect_job_result().times(1).returning(|_| {
		let mut rejection = problem(JOB_NOT_COMPLETED, 409);
		rejection.job_status = Some(JobStatus::Running);
		Err(ServiceError::Problem(rejection))
	});
	let uri = format!("location://jobs/{JOB_ID}/result");
	let error = read(&service, &uri).await.expect_err("no result yet");
	assert_eq!(error.code, ErrorCode::INVALID_PARAMS);
	assert!(error.message.contains("`running`"), "{}", error.message);
	assert!(error.message.contains(JOB_ID), "{}", error.message);
	assert_eq!(error.data, Some(json!({ "uri": uri })));
}
