//! Why a call to the service failed, and how a reply becomes a value or that failure.

use reqwest::{Response, StatusCode};
use serde::de::DeserializeOwned;

use crate::problems::{ABOUT_BLANK, ProblemDetails};

/// A failed call to the location service.
///
/// The display texts are fixed sentences without a URL, a status line or a response body, so an
/// error can be logged or relayed as it is. The cause of a transport failure is not kept, because
/// reqwest's error names the URL.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ServiceError {
	/// The service answered with an error status: its problem document, or, when the body is not
	/// one, a problem of type `about:blank` with the reply's status.
	#[error("the location service rejected the request")]
	Problem(ProblemDetails),
	/// The service cannot be reached: connection refused or reset, name resolution failure.
	#[error("the location service is unavailable")]
	Unavailable,
	/// The service did not answer within the request timeout.
	#[error("the location service did not answer in time")]
	Timeout,
	/// A success reply whose body is not the expected JSON.
	#[error("the location service sent an unexpected response")]
	UnexpectedResponse,
}

impl ServiceError {
	/// Classifies a failure to exchange a request and its reply, keeping nothing of its text.
	pub(crate) fn from_transport(error: &reqwest::Error) -> Self {
		// A connect timeout leaves the service unreached; only a timeout after that is the service's.
		if error.is_timeout() && !error.is_connect() {
			Self::Timeout
		} else {
			Self::Unavailable
		}
	}

	/// The error a reply with an error status stands for.
	pub(crate) async fn from_rejection(response: Response) -> Self {
		let status = response.status();
		// A body that cannot be read is no problem document either: the status alone remains.
		let body = response.bytes().await.unwrap_or_default();
		Self::Problem(problem(status, &body))
	}

	/// The error for an id no resource has: a 404 problem, as the service answers an unknown id
	/// and as a 404 reply reads without its problem document.
	pub(crate) fn not_found() -> Self {
		Self::Problem(status_problem(StatusCode::NOT_FOUND))
	}
}

/// Reads a reply of the service: the JSON value of a success, or the error the reply stands for.
/// A success without content (204) reads as JSON `null`, which `()` accepts.
///
/// # Errors
/// [`ServiceError::Problem`] for an error status, [`ServiceError::UnexpectedResponse`] for a
/// success whose body is not a `T`, and a transport error when the body cannot be read.
pub async fn read_reply<T: DeserializeOwned>(response: Response) -> Result<T, ServiceError> {
	let status = response.status();
	if !status.is_success() {
		return Err(ServiceError::from_rejection(response).await);
	}
	let body = response
		.bytes()
		.await
		.map_err(|error| ServiceError::from_transport(&error))?;
	let json: &[u8] = if status == StatusCode::NO_CONTENT {
		b"null"
	} else {
		&body
	};
	serde_json::from_slice(json).map_err(|_| ServiceError::UnexpectedResponse)
}

/// The problem an error reply stands for: its body when that is a problem document, otherwise a
/// problem built from the status alone.
fn problem(status: StatusCode, body: &[u8]) -> ProblemDetails {
	serde_json::from_slice(body).unwrap_or_else(|_| status_problem(status))
}

/// A problem of type `about:blank` that only its status describes.
fn status_problem(status: StatusCode) -> ProblemDetails {
	ProblemDetails {
		problem_type: ABOUT_BLANK.to_owned(),
		title: status.canonical_reason().unwrap_or("Error").to_owned(),
		status: status.as_u16(),
		detail: None,
		errors: Vec::new(),
		job_status: None,
	}
}
