//! Failed tool calls: the texts of their `isError` results, written for a model, with no URL,
//! status line or response body in them.

use location_client::{
	error::ServiceError,
	problems::{ErrorLocation, PLACE_NAME_TAKEN, ProblemDetails, VALIDATION_ERROR},
};
use rmcp::model::{CallToolResult, ContentBlock};

use crate::files::PointLocation;

/// The answer to every call while the service cannot be reached or does not answer in time.
pub const SERVICE_UNAVAILABLE: &str = "The location service is unavailable. Try again shortly.";
/// The answer to any other failure of the service.
pub const UNEXPECTED_RESPONSE: &str = "The location service returned an unexpected response.";

/// What a call names, so that a failure about it names it back.
#[derive(Debug, Clone, Copy, Default)]
pub struct Subject<'a> {
	/// The id of the place the call addresses.
	pub id: Option<&'a str>,
	/// The name the call gives a place.
	pub name: Option<&'a str>,
	/// Where the points the call sends sit in the file its `path` argument names, in their order.
	pub file: Option<&'a [PointLocation]>,
}

/// A failed tool call, as the text of its `isError` result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolFailure(String);

impl ToolFailure {
	/// A failure the tool finds itself, before calling the service.
	#[must_use]
	pub fn new(text: impl Into<String>) -> Self {
		Self(text.into())
	}

	/// The failure a service error stands for. A validation problem becomes one line per invalid
	/// argument, `<path>: <detail>`, a point of the `subject`'s file named by `path` and its place
	/// in the file; an unknown id and a taken name become a sentence naming the `subject`;
	/// everything else becomes a fixed sentence.
	#[must_use]
	pub fn service(error: &ServiceError, subject: Subject<'_>) -> Self {
		Self(match error {
			ServiceError::Problem(problem) => problem_text(problem, subject),
			ServiceError::Unavailable | ServiceError::Timeout => SERVICE_UNAVAILABLE.to_owned(),
			ServiceError::UnexpectedResponse => UNEXPECTED_RESPONSE.to_owned(),
		})
	}

	#[must_use]
	pub fn text(&self) -> &str {
		&self.0
	}
}

impl From<ToolFailure> for CallToolResult {
	fn from(failure: ToolFailure) -> Self {
		Self::error(vec![ContentBlock::text(failure.0)])
	}
}

/// Read by the structure of the problem, never by its text.
fn problem_text(problem: &ProblemDetails, subject: Subject<'_>) -> String {
	if problem.problem_type == VALIDATION_ERROR && !problem.errors.is_empty() {
		return problem
			.errors
			.iter()
			.map(|item| match argument_path(&item.location, subject.file) {
				path if path.is_empty() => item.detail.clone(),
				path => format!("{path}: {}", item.detail),
			})
			.collect::<Vec<_>>()
			.join("\n");
	}
	match subject {
		Subject {
			name: Some(name), ..
		} if problem.problem_type == PLACE_NAME_TAKEN => {
			format!("A place named `{name}` already exists.")
		}
		Subject { id: Some(id), .. } if problem.status == 404 => {
			format!("No place with id `{id}`.")
		}
		_ => UNEXPECTED_RESPONSE.to_owned(),
	}
}

/// The argument an invalid item is about, as a tool's input names it: a JSON Pointer into the
/// request body, `#/vertices/0/latitude`, becomes `vertices[0].latitude`, and a path or query
/// parameter keeps its name. The tools send their arguments under the same names, so the two match,
/// except for the points of a `file`, which the input names by `path`.
fn argument_path(location: &ErrorLocation, file: Option<&[PointLocation]>) -> String {
	let pointer = match location {
		ErrorLocation::Parameter(name) => return name.clone(),
		ErrorLocation::Pointer(pointer) => pointer,
	};
	let members: Vec<String> = pointer
		.strip_prefix('#')
		.unwrap_or(pointer)
		.split('/')
		.skip(1)
		.map(|token| token.replace("~1", "/").replace("~0", "~"))
		.collect();
	if let (Some(file), [points, point @ ..]) = (file, members.as_slice())
		&& points == "points"
	{
		return file_point_path(file, point);
	}
	let mut path = String::new();
	for member in members {
		if !member.is_empty() && member.bytes().all(|byte| byte.is_ascii_digit()) {
			path.push('[');
			path.push_str(&member);
			path.push(']');
		} else {
			if !path.is_empty() {
				path.push('.');
			}
			path.push_str(&member);
		}
	}
	path
}

/// A pointer below the `points` of a `file`, as `convert_file` names it: `path`, then the point's
/// place in the file and its member as far as the pointer names them, "path: line 7: `latitude`".
fn file_point_path(file: &[PointLocation], pointer: &[String]) -> String {
	let location = pointer
		.first()
		.and_then(|index| index.parse::<usize>().ok())
		.and_then(|index| file.get(index));
	match (location, pointer.get(1)) {
		(Some(location), Some(member)) => format!("path: {location}: `{member}`"),
		(Some(location), None) => format!("path: {location}"),
		(None, _) => "path".to_owned(),
	}
}
