//! Questions to the user: the origin an ENU conversion lacks, and the confirmation of a deletion.
//!
//! [`questioner::Questioner`] asks in the way of the call's protocol era: on 2026-07-28 with an
//! `input_required` result whose `requestState` [`state`] seals, on earlier revisions with an
//! `elicitation/create` request during the call. [`forms`] holds the two forms, and
//! [`origin::resolve_origin`] is the origin flow the three conversion tools share.

pub mod forms;
pub mod origin;
pub mod questioner;
pub mod state;

use serde::{Deserialize, Serialize};

/// The two questions; a sealed state names the one it was sealed for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Flow {
	/// The origin of an ENU conversion.
	Origin,
	/// The confirmation of a deletion.
	Deletion,
}

impl Flow {
	/// The key of the question in `inputRequests`, and of its answer in `inputResponses`.
	#[must_use]
	pub fn key(self) -> &'static str {
		match self {
			Self::Origin => "origin",
			Self::Deletion => "confirm",
		}
	}
}
