mod batch;
mod errors;
mod geodesy;
mod places;

use std::fmt::Debug;

use location_mcp_server::tools::{Halt, errors::ToolFailure};
use rmcp::model::{CallToolResponse, InputRequiredResult};

/// The failure a call that may ask the user ended with.
fn failure<T: Debug>(result: Result<T, Halt>) -> ToolFailure {
	match result {
		Err(Halt::Failure(failure)) => failure,
		other => panic!("a failure: {other:?}"),
	}
}

#[test]
fn a_failure_answers_an_error_result_and_a_question_an_input_required_one() {
	let CallToolResponse::Complete(result) =
		CallToolResponse::from(Halt::from(ToolFailure::new("origin: required.")))
	else {
		panic!("a result");
	};
	assert_eq!(result.is_error, Some(true));
	assert_eq!(
		result.content[0].as_text().map(|text| text.text.as_str()),
		Some("origin: required.")
	);
	let question = InputRequiredResult::from_request_state("sealed");
	let CallToolResponse::InputRequired(result) = CallToolResponse::from(Halt::Question(question))
	else {
		panic!("an input_required result");
	};
	assert_eq!(result.request_state.as_deref(), Some("sealed"));
}
