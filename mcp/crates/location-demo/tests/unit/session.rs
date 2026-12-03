// `level` is built on rmcp's deprecated logging API, and so are its tests.
#![allow(deprecated)]

use std::sync::{Arc, Mutex};

use location_demo::{
	commands::Command,
	connection::{MockConnection, Transport},
	questions::MockUser,
	session::{MAX_ROUNDS, Outcome, Session},
};
use mockall::Sequence;
use rmcp::{
	ServiceError,
	model::{
		CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, CreateTaskResult,
		ElicitRequestParams, ElicitResult, ElicitationAction, ErrorData, InputRequiredResult,
		JsonObject, LoggingLevel, ProtocolVersion, ServerCapabilities, ServerPeerInfo,
	},
};
use serde_json::{Value, json};

use crate::{Printed, output, scripted_terminal};

fn server(version: ProtocolVersion) -> ServerPeerInfo {
	ServerPeerInfo::new(version, ServerCapabilities::default())
}

/// A connection to a server of `version` with no other expectation.
fn connection(version: ProtocolVersion) -> MockConnection {
	let mut connection = MockConnection::new();
	connection
		.expect_server()
		.returning(move || server(version.clone()));
	connection.expect_transport().return_const(Transport::Stdio);
	connection
}

fn session(connection: MockConnection, user: MockUser) -> (Session, Printed) {
	let (terminal, printed) = scripted_terminal(&[]);
	let session = Session::new(Arc::new(connection), Arc::new(user), Arc::new(terminal));
	(session, printed)
}

fn to_enu() -> Command {
	let Value::Object(arguments) = json!({ "from": "llh", "to": "enu", "point": { "latitude": 48.8606, "longitude": 2.3376 } })
	else {
		unreachable!()
	};
	Command::Call {
		tool: "convert_coordinates".to_owned(),
		arguments,
	}
}

/// An `input_required` result asking for the origin under `origin`, with `state`.
fn asking_for_the_origin(state: &str) -> CallToolResponse {
	let result: InputRequiredResult = serde_json::from_value(json!({
		"resultType": "input_required",
		"inputRequests": {
			"origin": {
				"method": "elicitation/create",
				"params": {
					"mode": "form",
					"message": "Enter the origin.",
					"requestedSchema": {
						"type": "object",
						"properties": { "latitude": { "type": "number" } },
						"required": ["latitude"]
					}
				}
			}
		},
		"requestState": state
	}))
	.expect("an input_required result");
	CallToolResponse::InputRequired(result)
}

fn accepted() -> ElicitResult {
	ElicitResult::new(ElicitationAction::Accept).with_content(json!({ "latitude": 48.8584 }))
}

#[tokio::test]
async fn an_input_required_result_is_answered_and_sent_again_with_the_state_and_the_answers() {
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	let mut sequence = Sequence::new();
	connection
		.expect_call_tool_once()
		.withf(|request| {
			request.name == "convert_coordinates"
				&& request.request_state.is_none()
				&& request.input_responses.is_none()
		})
		.times(1)
		.in_sequence(&mut sequence)
		.returning(|_| Ok(asking_for_the_origin("sealed")));
	connection
		.expect_call_tool_once()
		.withf(|request: &CallToolRequestParams| {
			let answer = serde_json::to_value(accepted()).unwrap();
			request.request_state.as_deref() == Some("sealed")
				&& request
					.input_responses
					.as_ref()
					.and_then(|responses| responses.get("origin"))
					== Some(&answer)
				&& request
					.arguments
					.as_ref()
					.is_some_and(|arguments| arguments["to"] == "enu")
		})
		.times(1)
		.in_sequence(&mut sequence)
		.returning(|_| {
			Ok(CallToolResponse::Complete(CallToolResult::structured(
				json!({ "point": { "east": 3200.0, "north": 2400.0, "up": -1.2 } }),
			)))
		});
	let mut user = MockUser::new();
	user.expect_elicit()
		.withf(|request| {
			matches!(request, ElicitRequestParams::FormElicitationParams { message, .. } if message == "Enter the origin.")
		})
		.times(1)
		.returning(|_| accepted());
	let (session, printed) = session(connection, user);
	assert_eq!(session.run(&to_enu()).await, Outcome::Succeeded);
	assert_eq!(
		output(&printed),
		r#"{"point":{"east":3200.0,"north":2400.0,"up":-1.2}}"#
	);
}

#[tokio::test]
async fn a_declined_form_is_sent_back_and_its_error_result_fails_the_command() {
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	let declined = serde_json::to_value(ElicitResult::new(ElicitationAction::Decline)).unwrap();
	connection
		.expect_call_tool_once()
		.returning(move |request| {
			let answered = request
				.input_responses
				.as_ref()
				.and_then(|responses| responses.get("origin"));
			Ok(match answered {
				None => asking_for_the_origin("sealed"),
				Some(answer) => {
					assert_eq!(answer, &declined);
					CallToolResponse::Complete(CallToolResult::error(vec![ContentBlock::text(
						"origin: declined.",
					)]))
				}
			})
		})
		.times(2);
	let mut user = MockUser::new();
	user.expect_elicit()
		.times(1)
		.returning(|_| ElicitResult::new(ElicitationAction::Decline));
	let (session, printed) = session(connection, user);
	assert_eq!(session.run(&to_enu()).await, Outcome::Failed);
	assert_eq!(output(&printed), "Error: origin: declined.");
}

#[tokio::test]
async fn a_call_still_asking_after_the_round_limit_is_abandoned() {
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	connection
		.expect_call_tool_once()
		.times(MAX_ROUNDS)
		.returning(|_| Ok(asking_for_the_origin("sealed")));
	let mut user = MockUser::new();
	user.expect_elicit()
		.times(MAX_ROUNDS)
		.returning(|_| accepted());
	let (session, printed) = session(connection, user);
	assert_eq!(session.run(&to_enu()).await, Outcome::Failed);
	assert!(
		output(&printed).contains("after 10 rounds"),
		"{}",
		output(&printed)
	);
}

#[tokio::test]
async fn a_task_is_an_unexpected_response() {
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	connection.expect_call_tool_once().times(1).returning(|_| {
		let task: CreateTaskResult = serde_json::from_value(json!({
			"resultType": "task",
			"taskId": "t1",
			"status": "working",
			"createdAt": "2026-12-03T10:00:00Z",
			"lastUpdatedAt": "2026-12-03T10:00:00Z",
			"ttlMs": null
		}))
		.expect("a task");
		Ok(CallToolResponse::Task(task))
	});
	let (session, printed) = session(connection, MockUser::new());
	assert_eq!(session.run(&to_enu()).await, Outcome::Failed);
	assert!(output(&printed).starts_with("Unexpected response"));
}

#[tokio::test]
async fn a_protocol_error_prints_its_code_and_message_and_fails() {
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	connection
		.expect_read_resource()
		.withf(|uri| uri == "location://places/00000000-0000-0000-0000-000000000000")
		.times(1)
		.returning(|_| {
			Err(ServiceError::McpError(ErrorData::invalid_params(
				"Unknown resource",
				None,
			)))
		});
	let (session, printed) = session(connection, MockUser::new());
	let command = Command::Read {
		uri: "location://places/00000000-0000-0000-0000-000000000000".to_owned(),
	};
	assert_eq!(session.run(&command).await, Outcome::Failed);
	assert_eq!(output(&printed), "error -32602: Unknown resource");
}

#[tokio::test]
async fn level_on_2026_07_28_sends_nothing_and_fails() {
	// No `set_level` expectation: the mock fails the test if it is sent.
	let (session, printed) = session(connection(ProtocolVersion::V_2026_07_28), MockUser::new());
	assert_eq!(
		session.run(&Command::Level(LoggingLevel::Info)).await,
		Outcome::Failed
	);
	assert!(output(&printed).contains("2025-11-25 only"));
}

#[tokio::test]
async fn level_on_2025_11_25_sets_the_level() {
	let mut connection = connection(ProtocolVersion::V_2025_11_25);
	connection
		.expect_set_level()
		.withf(|level| *level == LoggingLevel::Info)
		.times(1)
		.returning(|_| Ok(()));
	let (session, _) = session(connection, MockUser::new());
	assert_eq!(
		session.run(&Command::Level(LoggingLevel::Info)).await,
		Outcome::Succeeded
	);
}

#[tokio::test]
async fn quit_is_a_usage_error_outside_a_session() {
	let (session, printed) = session(connection(ProtocolVersion::V_2026_07_28), MockUser::new());
	assert_eq!(session.run(&Command::Quit).await, Outcome::Failed);
	assert!(output(&printed).contains("`quit`"));
}

#[tokio::test]
async fn a_successful_listing_succeeds() {
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	connection
		.expect_list_tools()
		.times(1)
		.returning(|| Ok(Vec::new()));
	let (session, printed) = session(connection, MockUser::new());
	assert_eq!(session.run(&Command::Tools).await, Outcome::Succeeded);
	assert_eq!(output(&printed), "no tools");
}

#[tokio::test]
async fn a_prompt_is_got_with_its_arguments() {
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	let asked = Arc::new(Mutex::new(None));
	let recorded = Arc::clone(&asked);
	connection
		.expect_get_prompt()
		.times(1)
		.returning(move |name, arguments| {
			*recorded.lock().unwrap() = Some((name.to_owned(), arguments));
			Err(ServiceError::McpError(ErrorData::invalid_params(
				"place: no place has this id",
				None,
			)))
		});
	let (session, printed) = session(connection, MockUser::new());
	let Value::Object(arguments) = json!({ "place": "p1" }) else {
		unreachable!()
	};
	let command = Command::Prompt {
		name: "explore-place".to_owned(),
		arguments: arguments.clone(),
	};
	assert_eq!(session.run(&command).await, Outcome::Failed);
	assert_eq!(
		*asked.lock().unwrap(),
		Some(("explore-place".to_owned(), arguments as JsonObject))
	);
	assert_eq!(
		output(&printed),
		"error -32602: place: no place has this id"
	);
}

#[tokio::test]
async fn info_prints_the_banner_and_the_instructions() {
	let mut connection = MockConnection::new();
	connection.expect_server().returning(|| {
		server(ProtocolVersion::V_2025_11_25).with_instructions("Location services.")
	});
	connection.expect_transport().return_const(Transport::Http);
	let (session, printed) = session(connection, MockUser::new());
	assert_eq!(session.run(&Command::Info).await, Outcome::Succeeded);
	assert_eq!(
		output(&printed),
		"unnamed server\nrevision 2025-11-25 over Streamable HTTP\ncapabilities: none\n\nLocation services."
	);
}
