//! The URIs of the resources: `location://places/{id}`, `location://jobs/{id}` and
//! `location://jobs/{id}/result`, each id a UUID as the service writes it.

use std::{fmt, str::FromStr};

/// The template of a saved place.
pub const PLACE_TEMPLATE: &str = "location://places/{id}";
/// The template of a batch conversion job.
pub const JOB_TEMPLATE: &str = "location://jobs/{id}";
/// The template of the converted points of a completed job.
pub const JOB_RESULT_TEMPLATE: &str = "location://jobs/{id}/result";

const SCHEME: &str = "location://";

/// A resource, named by the id of the place or job it shows. Parsing accepts exactly the three
/// templates; displaying builds the URI.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ResourceUri {
	/// `location://places/{id}`
	Place(String),
	/// `location://jobs/{id}`
	Job(String),
	/// `location://jobs/{id}/result`
	JobResult(String),
}

/// A URI that matches none of the templates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the URI matches none of the resource templates")]
pub struct MalformedUri;

impl ResourceUri {
	/// The id of the place or job.
	#[must_use]
	pub fn id(&self) -> &str {
		match self {
			Self::Place(id) | Self::Job(id) | Self::JobResult(id) => id,
		}
	}
}

impl FromStr for ResourceUri {
	type Err = MalformedUri;

	fn from_str(uri: &str) -> Result<Self, Self::Err> {
		let path = uri.strip_prefix(SCHEME).ok_or(MalformedUri)?;
		match path.split('/').collect::<Vec<_>>().as_slice() {
			["places", id] if is_uuid(id) => Ok(Self::Place((*id).to_owned())),
			["jobs", id] if is_uuid(id) => Ok(Self::Job((*id).to_owned())),
			["jobs", id, "result"] if is_uuid(id) => Ok(Self::JobResult((*id).to_owned())),
			_ => Err(MalformedUri),
		}
	}
}

impl fmt::Display for ResourceUri {
	fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Place(id) => write!(formatter, "{SCHEME}places/{id}"),
			Self::Job(id) => write!(formatter, "{SCHEME}jobs/{id}"),
			Self::JobResult(id) => write!(formatter, "{SCHEME}jobs/{id}/result"),
		}
	}
}

/// The form the service writes ids in: 8-4-4-4-12 lowercase hexadecimal digits. Only that form
/// matches, so a subscription names a URI exactly as the notifications about it will.
fn is_uuid(id: &str) -> bool {
	id.len() == 36
		&& id.bytes().enumerate().all(|(index, byte)| match index {
			8 | 13 | 18 | 23 => byte == b'-',
			_ => byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte),
		})
}
