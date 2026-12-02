//! The questions, and the questioners the tool tests ask through.

mod forms;
mod origin;
mod questioner;
mod state;

use std::{future::ready, sync::Arc};

use location_mcp_server::elicitation::{
	Flow,
	questioner::{Call, MockClientAsker, Questioner},
	state::{RequestStates, STATE_TTL},
};
use rmcp::model::{
	ClientCapabilities, ElicitResult, ElicitationAction, InputResponses, JsonObject,
	ProtocolVersion, RequestStateCodec,
};
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

/// The tool the questioner tests ask within.
const TOOL: &str = "convert_coordinates";

/// States sealed with a fixed key that open for the server's time.
pub fn states() -> RequestStates {
	RequestStates::new(codec(), STATE_TTL)
}

pub fn codec() -> RequestStateCodec {
	RequestStateCodec::try_new([7; 32]).expect("a key of 32 bytes")
}

pub fn object(value: Value) -> JsonObject {
	let Value::Object(object) = value else {
		panic!("an object: {value}");
	};
	object
}

/// The arguments of the questioner tests' calls: an ENU conversion without origin.
fn arguments() -> JsonObject {
	object(json!({ "from": "llh", "to": "enu", "point": { "latitude": 1, "longitude": 2 } }))
}

/// A client that declares elicitation without a mode, which means form mode.
pub fn form_elicitation() -> ClientCapabilities {
	ClientCapabilities::builder().enable_elicitation().build()
}

/// A call of [`TOOL`] in the era of `version`, from a client that declares `capabilities`, which
/// `asker` asks during the call.
fn call(
	version: ProtocolVersion,
	capabilities: ClientCapabilities,
	asker: MockClientAsker,
) -> Call {
	Call {
		tool: TOOL,
		arguments: arguments(),
		protocol_version: Some(version),
		capabilities: Some(capabilities),
		request_state: None,
		input_responses: InputResponses::new(),
		asker: Arc::new(asker),
		cancelled: CancellationToken::new(),
	}
}

fn questioner(call: Call) -> Questioner {
	Questioner::new(&states(), call)
}

/// A questioner of a 2025-11-25 call whose client declares no elicitation.
pub fn without_elicitation() -> Questioner {
	questioner(call(
		ProtocolVersion::V_2025_11_25,
		ClientCapabilities::default(),
		MockClientAsker::new(),
	))
}

/// A questioner of a 2025-11-25 call whose client could be asked but must not be: its asker
/// expects no request.
pub fn not_to_be_asked() -> Questioner {
	questioner(call(
		ProtocolVersion::V_2025_11_25,
		form_elicitation(),
		MockClientAsker::new(),
	))
}

/// A questioner of a 2025-11-25 call whose client is asked once and answers `answer`.
pub fn answering(answer: ElicitResult) -> Questioner {
	let mut asker = MockClientAsker::new();
	asker
		.expect_ask()
		.times(1)
		.return_once(move |_| Box::pin(ready(Ok(answer))));
	questioner(call(
		ProtocolVersion::V_2025_11_25,
		form_elicitation(),
		asker,
	))
}

/// A questioner of a 2026-07-28 call whose client declares elicitation, on its first round.
pub fn first_round() -> Questioner {
	questioner(call(
		ProtocolVersion::V_2026_07_28,
		form_elicitation(),
		MockClientAsker::new(),
	))
}

pub fn accepted(content: Value) -> ElicitResult {
	ElicitResult::new(ElicitationAction::Accept).with_content(content)
}

pub fn declined() -> ElicitResult {
	ElicitResult::new(ElicitationAction::Decline)
}

pub fn canceled() -> ElicitResult {
	ElicitResult::new(ElicitationAction::Cancel)
}

#[test]
fn each_question_has_its_own_key() {
	assert_eq!(Flow::Origin.key(), "origin");
	assert_eq!(Flow::Deletion.key(), "confirm");
}
