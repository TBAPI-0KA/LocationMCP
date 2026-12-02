//! Places and batch jobs as resources: the listing of places, the templates, reads, and the
//! entries and links that describe a place or a job, shared by the listing and the tools.

pub mod completion;
pub mod uri;

use location_client::{
	error::ServiceError,
	jobs::{Job, JobStatus},
	places::Place,
	problems::{JOB_NOT_COMPLETED, ProblemDetails, VALIDATION_ERROR},
	service::LocationService,
};
use rmcp::{
	ErrorData,
	model::{
		Annotations, ListResourcesResult, ReadResourceResult, Resource, ResourceContents,
		ResourceTemplate,
	},
};
use serde::Serialize;
use serde_json::json;

use crate::{
	batch::point_noun,
	tools::errors::{SERVICE_UNAVAILABLE, UNEXPECTED_RESPONSE},
};
use uri::{JOB_RESULT_TEMPLATE, JOB_TEMPLATE, PLACE_TEMPLATE, ResourceUri};

/// The MIME type of every resource.
pub const JSON_MIME_TYPE: &str = "application/json";
/// Places per page of `resources/list`, the service's default page size.
pub const PAGE_SIZE: u32 = 50;

/// The answer to a listing with a cursor the service cannot decode.
pub const INVALID_CURSOR: &str = "The cursor is not valid; list again without it.";

/// The three templates, in the order the listing shows them.
#[must_use]
pub fn templates() -> Vec<ResourceTemplate> {
	vec![
		ResourceTemplate::new(PLACE_TEMPLATE, "place")
			.with_title("Place")
			.with_description(
				"A saved place: id, name, optional description, latitude and longitude in \
				 degrees and height in meters on the WGS 84 datum, tags, and creation and update \
				 times.",
			)
			.with_mime_type(JSON_MIME_TYPE),
		ResourceTemplate::new(JOB_TEMPLATE, "job")
			.with_title("Batch conversion job")
			.with_description(
				"A batch conversion job: its status (queued, running, completed, failed or \
				 cancelled), the frames it converts between, and its progress as `processed` of \
				 `total` points.",
			)
			.with_mime_type(JSON_MIME_TYPE),
		ResourceTemplate::new(JOB_RESULT_TEMPLATE, "job_result")
			.with_title("Batch conversion result")
			.with_description(
				"The converted points of a completed batch conversion job, in input order.",
			)
			.with_mime_type(JSON_MIME_TYPE),
	]
}

/// One page of places as resources, at most [`PAGE_SIZE`], after the page that returned
/// `cursor`; the service's cursor is the MCP cursor, unchanged.
///
/// # Errors
/// `-32602` for a cursor the service cannot decode; `-32603` when the service fails.
pub async fn list(
	service: &dyn LocationService,
	cursor: Option<String>,
) -> Result<ListResourcesResult, ErrorData> {
	let page = service
		.list_places(PAGE_SIZE, cursor)
		.await
		.map_err(|error| match &error {
			ServiceError::Problem(problem) if problem.problem_type == VALIDATION_ERROR => {
				ErrorData::invalid_params(INVALID_CURSOR, None)
			}
			_ => service_error(&error),
		})?;
	let mut result =
		ListResourcesResult::with_all_items(page.items.iter().map(place_resource).collect());
	result.next_cursor = page.next_cursor;
	Ok(result)
}

/// The resource at `uri`: one `application/json` text content with the place, the job or the
/// job's result as the service represents it.
///
/// # Errors
/// A not-found error (`-32002`, which rmcp reports as `-32602` to 2026-07-28 clients) with
/// `data.uri` for a URI that matches no template or names no place or job; `-32602` naming the
/// job's status for the result of a job that has not completed; `-32603` when the service fails.
pub async fn read(
	service: &dyn LocationService,
	uri: &str,
) -> Result<ReadResourceResult, ErrorData> {
	let Ok(resource) = uri.parse::<ResourceUri>() else {
		return Err(not_a_resource(uri));
	};
	let id = resource.id();
	let text = match &resource {
		ResourceUri::Place(_) => service.get_place(id).await.map(|place| to_json(&place)),
		ResourceUri::Job(_) => service.get_job(id).await.map(|job| to_json(&job)),
		ResourceUri::JobResult(_) => service.job_result(id).await.map(|result| to_json(&result)),
	}
	.map_err(|error| read_error(&error, &resource, uri))?;
	Ok(ReadResourceResult::new(vec![
		ResourceContents::text(text, uri).with_mime_type(JSON_MIME_TYPE),
	]))
}

/// A place as `resources/list` lists it: its link, with the name as title and the update time as
/// `annotations.lastModified`.
#[must_use]
pub fn place_resource(place: &Place) -> Resource {
	let mut annotations = Annotations::default();
	annotations.last_modified = Some(place.updated_at.clone());
	place_link(place)
		.with_title(&place.name)
		.with_annotations(annotations)
}

/// The `resource_link` of a place: its URI, its name, the MIME type, and its description, or
/// its coordinates in words when it has none.
#[must_use]
pub fn place_link(place: &Place) -> Resource {
	Resource::new(
		ResourceUri::Place(place.id.clone()).to_string(),
		&place.name,
	)
	.with_description(place_description(place))
	.with_mime_type(JSON_MIME_TYPE)
}

/// The `resource_link` of a batch job: its URI, the template's name and title, the MIME type, and
/// its state in words.
#[must_use]
pub fn job_link(job: &Job) -> Resource {
	Resource::new(ResourceUri::Job(job.id.clone()).to_string(), "job")
		.with_title("Batch conversion job")
		.with_description(format!(
			"The job, {}: {} of {} {} from `{}` to `{}`.",
			status_name(job.status),
			job.processed,
			job.total,
			point_noun(job.total),
			job.from,
			job.to
		))
		.with_mime_type(JSON_MIME_TYPE)
}

/// The `resource_link` of the converted points of a completed job.
#[must_use]
pub fn job_result_link(job: &Job) -> Resource {
	Resource::new(
		ResourceUri::JobResult(job.id.clone()).to_string(),
		"job_result",
	)
	.with_title("Batch conversion result")
	.with_description(format!(
		"The {} converted {} in `{}`, in input order.",
		job.total,
		point_noun(job.total),
		job.to
	))
	.with_mime_type(JSON_MIME_TYPE)
}

/// The error for a URI that matches no template: not found (`-32002`, which rmcp reports as
/// `-32602` to 2026-07-28 clients), with `data.uri`.
#[must_use]
pub fn not_a_resource(uri: &str) -> ErrorData {
	ErrorData::resource_not_found(
		format!(
			"No resource at `{uri}`: the resources are `{PLACE_TEMPLATE}`, `{JOB_TEMPLATE}` and \
			 `{JOB_RESULT_TEMPLATE}`."
		),
		Some(json!({ "uri": uri })),
	)
}

/// The protocol error for a failure of the service during a listing, a read or a completion:
/// `-32603` with a fixed sentence.
#[must_use]
pub fn service_error(error: &ServiceError) -> ErrorData {
	let message = match error {
		ServiceError::Unavailable | ServiceError::Timeout => SERVICE_UNAVAILABLE,
		ServiceError::Problem(_) | ServiceError::UnexpectedResponse => UNEXPECTED_RESPONSE,
	};
	ErrorData::internal_error(message, None)
}

/// The protocol error for a failure of the service to read what an id names. A 404 and a
/// validation problem, the service rejecting the id's form, both mean that nothing has the id:
/// that is `unknown`, the error of the caller that names the id or its argument. Any other failure
/// is [`service_error`].
#[must_use]
pub fn unknown_id_error(error: &ServiceError, unknown: impl FnOnce() -> ErrorData) -> ErrorData {
	match error {
		ServiceError::Problem(problem)
			if problem.status == 404 || problem.problem_type == VALIDATION_ERROR =>
		{
			unknown()
		}
		_ => service_error(error),
	}
}

fn place_description(place: &Place) -> String {
	place
		.description
		.clone()
		.unwrap_or_else(|| place_coordinates(place))
}

/// The coordinates of a place in words: "48.8584 degrees north, 2.2945 degrees east, 0 m height".
pub(crate) fn place_coordinates(place: &Place) -> String {
	let north_south = if place.latitude < 0.0 {
		"south"
	} else {
		"north"
	};
	let east_west = if place.longitude < 0.0 {
		"west"
	} else {
		"east"
	};
	format!(
		"{} degrees {north_south}, {} degrees {east_west}, {} m height",
		place.latitude.abs(),
		place.longitude.abs(),
		place.height
	)
}

/// The service's JSON of a DTO it answered; plain data always serializes.
pub(crate) fn to_json(value: &impl Serialize) -> String {
	serde_json::to_string(value).expect("a DTO of the service serializes to JSON")
}

fn read_error(error: &ServiceError, resource: &ResourceUri, uri: &str) -> ErrorData {
	let id = resource.id();
	if let ServiceError::Problem(problem) = error
		&& problem.problem_type == JOB_NOT_COMPLETED
	{
		return ErrorData::invalid_params(not_completed(id, problem), Some(json!({ "uri": uri })));
	}
	unknown_id_error(error, || {
		let message = match resource {
			ResourceUri::Place(_) => format!("No place with id `{id}`."),
			ResourceUri::Job(_) | ResourceUri::JobResult(_) => format!("No job with id `{id}`."),
		};
		ErrorData::resource_not_found(message, Some(json!({ "uri": uri })))
	})
}

fn not_completed(id: &str, problem: &ProblemDetails) -> String {
	match problem.job_status {
		Some(status) => format!(
			"Job `{id}` has no result yet: its status is `{}`, and only a completed job has one.",
			status_name(status)
		),
		None => format!("Job `{id}` has no result yet: only a completed job has one."),
	}
}

fn status_name(status: JobStatus) -> &'static str {
	match status {
		JobStatus::Queued => "queued",
		JobStatus::Running => "running",
		JobStatus::Completed => "completed",
		JobStatus::Failed => "failed",
		JobStatus::Cancelled => "cancelled",
	}
}
