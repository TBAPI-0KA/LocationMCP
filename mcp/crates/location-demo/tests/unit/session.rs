// `level` is built on rmcp's deprecated logging API, and so are its tests.
#![allow(deprecated)]

use std::{
	sync::{Arc, Mutex},
	time::Duration,
};

use location_demo::{
	cancellation::Cancellation,
	commands::Command,
	connection::{MockConnection, Transport},
	questions::MockUser,
	session::{MAX_ROUNDS, Outcome, POLL_INTERVAL, Session},
};
use mockall::Sequence;
use rmcp::{
	ServiceError,
	model::{
		CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ElicitRequestParams,
		ElicitResult, ElicitationAction, ErrorData, GetTaskResult, InputRequiredResult, JsonObject,
		LoggingLevel, ProtocolVersion, ServerCapabilities, ServerPeerInfo,
	},
};
use serde_json::{Value, json};
use tokio::time::Instant;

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

/// Runs `command` with a cancellation that is never triggered.
async fn run(session: &Session, command: &Command) -> Outcome {
	session.run(command, &Cancellation::new()).await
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
	assert_eq!(run(&session, &to_enu()).await, Outcome::Succeeded);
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
	assert_eq!(run(&session, &to_enu()).await, Outcome::Failed);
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
	assert_eq!(run(&session, &to_enu()).await, Outcome::Failed);
	assert!(
		output(&printed).contains("after 10 rounds"),
		"{}",
		output(&printed)
	);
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
	assert_eq!(run(&session, &command).await, Outcome::Failed);
	assert_eq!(output(&printed), "error -32602: Unknown resource");
}

#[tokio::test]
async fn level_on_2026_07_28_sends_nothing_and_fails() {
	// No `set_level` expectation: the mock fails the test if it is sent.
	let (session, printed) = session(connection(ProtocolVersion::V_2026_07_28), MockUser::new());
	assert_eq!(
		run(&session, &Command::Level(LoggingLevel::Info)).await,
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
		run(&session, &Command::Level(LoggingLevel::Info)).await,
		Outcome::Succeeded
	);
}

#[tokio::test]
async fn quit_is_a_usage_error_outside_a_session() {
	let (session, printed) = session(connection(ProtocolVersion::V_2026_07_28), MockUser::new());
	assert_eq!(run(&session, &Command::Quit).await, Outcome::Failed);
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
	assert_eq!(run(&session, &Command::Tools).await, Outcome::Succeeded);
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
	assert_eq!(run(&session, &command).await, Outcome::Failed);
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
	assert_eq!(run(&session, &Command::Info).await, Outcome::Succeeded);
	assert_eq!(
		output(&printed),
		"unnamed server\nrevision 2025-11-25 over Streamable HTTP\ncapabilities: none\n\nLocation services."
	);
}

/// A batch call answered with task `t1`, "Queued", suggesting `interval_ms` when given.
fn convert_file(connection: &mut MockConnection, interval_ms: Option<u64>) -> Command {
	let mut task = json!({
		"resultType": "task",
		"taskId": "t1",
		"status": "working",
		"statusMessage": "Queued",
		"createdAt": "2026-12-03T10:00:00Z",
		"lastUpdatedAt": "2026-12-03T10:00:00Z",
		"ttlMs": null
	});
	if let Some(interval_ms) = interval_ms {
		task["pollIntervalMs"] = json!(interval_ms);
	}
	connection
		.expect_call_tool_once()
		.times(1)
		.returning(move |_| {
			Ok(CallToolResponse::Task(
				serde_json::from_value(task.clone()).expect("a task"),
			))
		});
	let Value::Object(arguments) = json!({ "path": "samples/grid-1000.csv", "to": "ecef" }) else {
		unreachable!()
	};
	Command::Call {
		tool: "convert_file".to_owned(),
		arguments,
	}
}

/// Task `t1` as `tasks/get` reads it, with `fields` such as its status and its payload.
fn read(fields: &Value) -> GetTaskResult {
	let mut task = json!({
		"taskId": "t1",
		"createdAt": "2026-12-03T10:00:00Z",
		"lastUpdatedAt": "2026-12-03T10:00:01Z",
		"ttlMs": null,
		"pollIntervalMs": 500
	});
	for (key, value) in fields.as_object().expect("fields") {
		task[key] = value.clone();
	}
	serde_json::from_value(task).expect("a task")
}

fn working(message: &str) -> GetTaskResult {
	read(&json!({ "status": "working", "statusMessage": message }))
}

fn completed(result: &CallToolResult) -> GetTaskResult {
	read(&json!({ "status": "completed", "result": result }))
}

fn cancelled() -> GetTaskResult {
	read(&json!({ "status": "cancelled" }))
}

/// Expects the reads of task `t1` to answer `reads` in order, each recorded with the time it came.
fn reads(
	connection: &mut MockConnection,
	sequence: &mut Sequence,
	reads: Vec<GetTaskResult>,
) -> Arc<Mutex<Vec<Instant>>> {
	let times = Arc::new(Mutex::new(Vec::new()));
	for read in reads {
		let recorded = Arc::clone(&times);
		connection
			.expect_get_task()
			.withf(|id| id == "t1")
			.times(1)
			.in_sequence(sequence)
			.returning(move |_| {
				recorded.lock().unwrap().push(Instant::now());
				Ok(read.clone())
			});
	}
	times
}

#[tokio::test(start_paused = true)]
async fn a_task_is_read_at_its_interval_and_each_new_status_message_printed_once() {
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	let command = convert_file(&mut connection, Some(500));
	let mut sequence = Sequence::new();
	let result = CallToolResult::success(vec![ContentBlock::text("Converted 3 points.")]);
	let times = reads(
		&mut connection,
		&mut sequence,
		vec![
			working("Queued"),
			working("Converted 1 of 3 points"),
			working("Converted 1 of 3 points"),
			completed(&result),
		],
	);
	let (session, printed) = session(connection, MockUser::new());
	let started = Instant::now();
	assert_eq!(run(&session, &command).await, Outcome::Succeeded);
	assert_eq!(
		output(&printed),
		"task t1: working, Queued\n\
		 task t1: working, Converted 1 of 3 points\n\
		 task t1: completed\n\
		 Converted 3 points."
	);
	let elapsed: Vec<Duration> = times
		.lock()
		.unwrap()
		.iter()
		.map(|time| time.duration_since(started))
		.collect();
	assert_eq!(elapsed, [500, 1000, 1500, 2000].map(Duration::from_millis));
}

#[tokio::test(start_paused = true)]
async fn a_task_without_an_interval_is_read_every_second() {
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	let command = convert_file(&mut connection, None);
	let mut sequence = Sequence::new();
	let result = CallToolResult::success(vec![ContentBlock::text("Converted 3 points.")]);
	let times = reads(&mut connection, &mut sequence, vec![completed(&result)]);
	let (session, _) = session(connection, MockUser::new());
	let started = Instant::now();
	assert_eq!(run(&session, &command).await, Outcome::Succeeded);
	assert_eq!(
		times.lock().unwrap()[0].duration_since(started),
		POLL_INTERVAL
	);
}

#[tokio::test(start_paused = true)]
async fn a_task_completed_with_an_error_result_fails_the_command() {
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	let command = convert_file(&mut connection, Some(500));
	let mut sequence = Sequence::new();
	let result = CallToolResult::error(vec![ContentBlock::text("The batch job failed.")]);
	reads(&mut connection, &mut sequence, vec![completed(&result)]);
	let (session, printed) = session(connection, MockUser::new());
	assert_eq!(run(&session, &command).await, Outcome::Failed);
	assert!(
		output(&printed).ends_with("task t1: completed\nError: The batch job failed."),
		"{}",
		output(&printed)
	);
}

#[tokio::test(start_paused = true)]
async fn a_failed_task_prints_its_error() {
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	let command = convert_file(&mut connection, Some(500));
	let mut sequence = Sequence::new();
	let failed = read(&json!({
		"status": "failed",
		"error": { "code": -32603, "message": "The location service is unavailable." }
	}));
	reads(&mut connection, &mut sequence, vec![failed]);
	let (session, printed) = session(connection, MockUser::new());
	assert_eq!(run(&session, &command).await, Outcome::Failed);
	assert!(
		output(&printed)
			.ends_with("task t1: failed\nerror -32603: The location service is unavailable."),
		"{}",
		output(&printed)
	);
}

#[tokio::test(start_paused = true)]
async fn a_task_cancelled_by_another_client_fails_the_command() {
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	let command = convert_file(&mut connection, Some(500));
	let mut sequence = Sequence::new();
	reads(&mut connection, &mut sequence, vec![cancelled()]);
	let (session, printed) = session(connection, MockUser::new());
	assert_eq!(run(&session, &command).await, Outcome::Failed);
	assert!(output(&printed).ends_with("task t1: cancelled"));
}

#[tokio::test(start_paused = true)]
async fn a_cancelled_task_gets_tasks_cancel_and_is_followed_to_cancelled() {
	let cancellation = Cancellation::new();
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	let command = convert_file(&mut connection, Some(500));
	let mut sequence = Sequence::new();
	let pressed = cancellation.clone();
	connection
		.expect_get_task()
		.times(1)
		.in_sequence(&mut sequence)
		.returning(move |_| {
			// Ctrl+C after the first status message.
			pressed.trigger();
			Ok(working("Converted 1 of 3 points"))
		});
	connection
		.expect_cancel_task()
		.withf(|id| id == "t1")
		.times(1)
		.in_sequence(&mut sequence)
		.returning(|_| Ok(()));
	reads(&mut connection, &mut sequence, vec![cancelled()]);
	let (session, printed) = session(connection, MockUser::new());
	assert_eq!(
		session.run(&command, &cancellation).await,
		Outcome::Cancelled
	);
	assert_eq!(
		output(&printed),
		"task t1: working, Queued\n\
		 task t1: working, Converted 1 of 3 points\n\
		 task t1: cancelled"
	);
}

#[tokio::test(start_paused = true)]
async fn a_task_that_completes_before_its_cancellation_prints_its_result() {
	let cancellation = Cancellation::new();
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	let command = convert_file(&mut connection, Some(500));
	let mut sequence = Sequence::new();
	let pressed = cancellation.clone();
	connection
		.expect_get_task()
		.times(1)
		.in_sequence(&mut sequence)
		.returning(move |_| {
			pressed.trigger();
			Ok(working("Converted 3 of 3 points"))
		});
	connection
		.expect_cancel_task()
		.times(1)
		.in_sequence(&mut sequence)
		.returning(|_| Ok(()));
	let result = CallToolResult::success(vec![ContentBlock::text("Converted 3 points.")]);
	reads(&mut connection, &mut sequence, vec![completed(&result)]);
	let (session, printed) = session(connection, MockUser::new());
	assert_eq!(
		session.run(&command, &cancellation).await,
		Outcome::Succeeded
	);
	assert!(output(&printed).ends_with("task t1: completed\nConverted 3 points."));
}

#[tokio::test(start_paused = true)]
async fn a_second_cancellation_stops_following_the_task() {
	let cancellation = Cancellation::new();
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	let command = convert_file(&mut connection, Some(500));
	let mut sequence = Sequence::new();
	let pressed = cancellation.clone();
	connection
		.expect_get_task()
		.times(1)
		.in_sequence(&mut sequence)
		.returning(move |_| {
			pressed.trigger();
			Ok(working("Converted 1 of 3 points"))
		});
	let pressed = cancellation.clone();
	connection
		.expect_cancel_task()
		.times(1)
		.in_sequence(&mut sequence)
		.returning(move |_| {
			// The second Ctrl+C, while the cancellation is asked.
			pressed.trigger();
			Ok(())
		});
	// No other read: the mock fails the test if one is sent.
	let (session, printed) = session(connection, MockUser::new());
	assert_eq!(
		session.run(&command, &cancellation).await,
		Outcome::Cancelled
	);
	assert!(
		output(&printed).ends_with("Stopped following task t1; it is left to the server."),
		"{}",
		output(&printed)
	);
}

#[tokio::test]
async fn a_cancelled_call_is_abandoned_and_prints_cancelled() {
	let cancellation = Cancellation::new();
	cancellation.trigger();
	let mut connection = connection(ProtocolVersion::V_2025_11_25);
	// Sent, perhaps, but its answer is not awaited.
	connection
		.expect_call_tool_once()
		.times(0..=1)
		.returning(|_| {
			Ok(CallToolResponse::Complete(CallToolResult::success(vec![
				ContentBlock::text("Converted 3 points."),
			])))
		});
	let (session, printed) = session(connection, MockUser::new());
	assert_eq!(
		session.run(&to_enu(), &cancellation).await,
		Outcome::Cancelled
	);
	assert_eq!(output(&printed), "cancelled");
}

#[tokio::test]
async fn a_cancelled_request_is_abandoned_and_prints_cancelled() {
	let cancellation = Cancellation::new();
	cancellation.trigger();
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	connection
		.expect_list_tools()
		.times(0..=1)
		.returning(|| Ok(Vec::new()));
	let (session, printed) = session(connection, MockUser::new());
	assert_eq!(
		session.run(&Command::Tools, &cancellation).await,
		Outcome::Cancelled
	);
	assert_eq!(output(&printed), "cancelled");
}

#[tokio::test]
async fn unsubscribe_is_refused_as_one_command() {
	let (session, printed) = session(connection(ProtocolVersion::V_2025_11_25), MockUser::new());
	let command = Command::Unsubscribe {
		uri: "location://places/p1".to_owned(),
	};
	assert_eq!(
		session.run_once(&command, &Cancellation::new()).await,
		Outcome::Failed
	);
	assert!(output(&printed).contains("`unsubscribe`"));
}

#[tokio::test]
async fn subscribe_as_one_command_follows_until_cancelled_and_succeeds() {
	let cancellation = Cancellation::new();
	let mut connection = connection(ProtocolVersion::V_2025_11_25);
	let pressed = cancellation.clone();
	connection
		.expect_subscribe()
		.withf(|uri| uri == "location://places/p1")
		.times(1)
		.returning(move |_| {
			// Ctrl+C comes later, while the changes are printed.
			let pressed = pressed.clone();
			tokio::spawn(async move { pressed.trigger() });
			Ok(())
		});
	let (session, printed) = session(connection, MockUser::new());
	let command = Command::Subscribe {
		uri: "location://places/p1".to_owned(),
	};
	assert_eq!(
		session.run_once(&command, &cancellation).await,
		Outcome::Succeeded
	);
	assert_eq!(output(&printed), "Subscribed to location://places/p1.");
}
