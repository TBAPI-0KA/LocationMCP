//! The origin flow of the three conversion tools: a conversion from or to `enu` without `origin`
//! asks the user for it.

use location_client::coordinates::{Frame, LlhPoint};
use serde_json::Value;

use super::{
	forms,
	questioner::{Asked, Questioner},
};
use crate::tools::{Halt, errors::ToolFailure};

/// The answer to a client that cannot be asked, as before conversions asked.
const REQUIRED: &str = "origin: required when `from` or `to` is `enu`, as the LLH point at the \
	origin of the local tangent plane.";
/// The answer when the user was asked and gave no origin.
const NOT_GIVEN: &str = "origin: required when `from` or `to` is `enu`; the user was asked for \
	it and gave none.";
/// The answer when the user gave something that is no LLH point.
const NOT_A_POINT: &str = "origin: the answer is not an LLH point, with latitude in [-90, 90] \
	and longitude in [-180, 180] degrees.";

/// The origin of a conversion from `from`, when it is known, into `to`. `origin` when the call
/// gives one or neither frame is ENU; otherwise the user's answer, asked through `questioner`.
///
/// # Errors
/// [`Halt::Question`] while the client is asked through an `input_required` result, and
/// [`Halt::Failure`] naming `origin` when the client cannot be asked, the user declines or
/// cancels, or the answer is not an LLH point.
pub async fn resolve_origin(
	questioner: &Questioner,
	from: Option<Frame>,
	to: Frame,
	origin: Option<LlhPoint>,
) -> Result<Option<LlhPoint>, Halt> {
	if origin.is_some() || (from != Some(Frame::Enu) && to != Frame::Enu) {
		return Ok(origin);
	}
	match questioner.ask(forms::origin()).await {
		Asked::Accepted(content) => answered_origin(content)
			.map(Some)
			.ok_or_else(|| ToolFailure::new(NOT_A_POINT).into()),
		Asked::Declined | Asked::Canceled => Err(ToolFailure::new(NOT_GIVEN).into()),
		Asked::Unsupported => Err(ToolFailure::new(REQUIRED).into()),
		Asked::InputRequired(result) => Err(Halt::Question(result)),
	}
}

/// The content of an accepted origin form as an LLH point within the form's ranges.
fn answered_origin(content: Option<Value>) -> Option<LlhPoint> {
	let point: LlhPoint = serde_json::from_value(content?).ok()?;
	let in_range =
		(-90.0..=90.0).contains(&point.latitude) && (-180.0..=180.0).contains(&point.longitude);
	in_range.then_some(point)
}
