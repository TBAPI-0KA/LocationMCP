//! RFC 9457 problem details: how the service reports a failed request.

use serde::Deserialize;

use crate::jobs::JobStatus;

/// Type of a problem that only its status describes.
pub const ABOUT_BLANK: &str = "about:blank";
/// Type of a request that does not match its schema; `errors` lists the invalid fields.
pub const VALIDATION_ERROR: &str = "/api/v1/problems/validation-error";
/// Type of a place name already in use, regardless of case.
pub const PLACE_NAME_TAKEN: &str = "/api/v1/problems/place-name-taken";
/// Type of a result asked for before its job completed; carries `jobStatus`.
pub const JOB_NOT_COMPLETED: &str = "/api/v1/problems/job-not-completed";
/// Type of a cancellation of a job that completed or failed; carries `jobStatus`.
pub const JOB_FINISHED: &str = "/api/v1/problems/job-finished";

/// A problem document, with the members of every problem type the service uses.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProblemDetails {
	/// One of the type constants of this module, or another URI reference.
	#[serde(rename = "type")]
	pub problem_type: String,
	pub title: String,
	/// The HTTP status of the reply.
	pub status: u16,
	pub detail: Option<String>,
	/// The invalid fields of a validation problem; empty for other types.
	#[serde(default)]
	pub errors: Vec<ValidationErrorItem>,
	/// The status of the job a job problem concerns.
	pub job_status: Option<JobStatus>,
}

/// One invalid field of a validation problem.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ValidationErrorItem {
	pub detail: String,
	#[serde(flatten)]
	pub location: ErrorLocation,
}

/// Where an invalid value is: in the body, or in a path or query parameter.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ErrorLocation {
	/// A JSON Pointer into the body, in URI fragment form: `#/point/latitude`, `#/points/3/x`.
	Pointer(String),
	/// The name of a path or query parameter, such as `limit`.
	Parameter(String),
}
