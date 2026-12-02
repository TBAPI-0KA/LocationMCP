//! 2026-07-28: the questions arrive as `input_required` results, answered by retrying the call
//! with the echoed `requestState` and the `inputResponses`.

use std::{
	sync::{Arc, Mutex},
	time::Duration,
};

use location_client::{
	conversions::{BatchConversionRequest, SourcePoints},
	coordinates::EnuPoint,
	jobs::JobStatus,
	service::{LocationService, MockLocationService},
};
use location_mcp_server::{
	batch::{Batches, watcher::MockJobWatcher},
	elicitation::{
		Flow, forms,
		state::{Rejected, RequestStates},
	},
	files::{FilePoints, MockFileAccess, PointLocation},
};
use rmcp::model::{
	CallToolRequestParams, CallToolResponse, CallToolResult, ClientCapabilities,
	ElicitRequestParams, ElicitResult, ElicitationAction, InputRequest, JsonObject,
	RequestStateCodec,
};
use serde_json::{Value, json};

use super::{
	Answering, Client, ORIGIN, accepted, answer, connect, connect_with, converting, deletion,
	eiffel_tower, form_elicitation, holding_the_tower, job, origin, to_enu,
	without_form_elicitation,
};
use crate::support::{
	Era, call, error_text, eventually, request_states, structured, unused_batches, within,
};

fn request(name: &'static str, arguments: Value) -> CallToolRequestParams {
	let Value::Object(arguments) = arguments else {
		panic!("tool arguments are an object");
	};
	CallToolRequestParams::new(name).with_arguments(arguments)
}

/// `first` retried with the echoed `state` and the answers in `responses`.
fn retry(
	first: &CallToolRequestParams,
	state: Option<&str>,
	responses: &[(&str, ElicitResult)],
) -> CallToolRequestParams {
	let mut retry = first.clone();
	retry.request_state = state.map(str::to_owned);
	retry.input_responses = Some(
		responses
			.iter()
			.map(|(key, response)| {
				let response = serde_json::to_value(response).expect("a response");
				((*key).to_owned(), response)
			})
			.collect(),
	);
	retry
}

async fn once(client: &Client, request: CallToolRequestParams) -> CallToolResponse {
	within("tools/call", client.call_tool_once(request))
		.await
		.expect("a response")
}

/// The state and the request of an `input_required` response that asks one question, under `key`.
fn question(response: CallToolResponse, key: &str) -> (String, ElicitRequestParams) {
	let CallToolResponse::InputRequired(result) = response else {
		panic!("an input_required result: {response:?}");
	};
	let mut requests = result.input_requests.expect("input requests");
	assert_eq!(requests.len(), 1, "{requests:?}");
	let Some(InputRequest::Elicitation(request)) = requests.remove(key) else {
		panic!("an elicitation under `{key}`: {requests:?}");
	};
	let state = result.request_state.expect("a request state");
	assert_ne!(state, "");
	(state, request.params)
}

fn complete(response: CallToolResponse) -> CallToolResult {
	match response {
		CallToolResponse::Complete(result) => result,
		other => panic!("a result: {other:?}"),
	}
}

/// A client that declares form elicitation and is asked only through results.
fn asked_through_results() -> Answering {
	Answering::new(Era::Modern, form_elicitation(), [])
}

/// A service that must not be called: the mock has no expectations.
fn no_service() -> Arc<dyn LocationService> {
	Arc::new(MockLocationService::new())
}

#[tokio::test]
async fn the_first_round_answers_input_required_with_the_form_and_a_sealed_state() {
	let client = connect(no_service(), Era::Modern, asked_through_results()).await;
	let response = once(&client, request("convert_coordinates", to_enu())).await;
	let (state, asked) = question(response, "origin");
	assert_eq!(
		request_states().open(
			&state,
			Flow::Origin,
			"convert_coordinates",
			&object(to_enu())
		),
		Ok(())
	);
	assert_eq!(
		asked,
		ElicitRequestParams::FormElicitationParams {
			meta: None,
			message: forms::origin().message,
			requested_schema: forms::origin().schema,
		}
	);
}

#[tokio::test]
async fn an_accepted_retry_converts_relative_to_the_answered_origin() {
	let client = connect(converting(), Era::Modern, asked_through_results()).await;
	let first = request("convert_coordinates", to_enu());
	let (state, _) = question(once(&client, first.clone()).await, "origin");
	let response = once(
		&client,
		retry(&first, Some(&state), &[("origin", accepted(origin()))]),
	)
	.await;
	assert_eq!(
		structured(&complete(response)),
		&json!({ "point": { "east": 3200.0, "north": 2400.0, "up": -1.2 } })
	);
}

#[tokio::test]
async fn a_declined_retry_names_origin_and_calls_no_service() {
	let client = connect(no_service(), Era::Modern, asked_through_results()).await;
	let first = request("convert_coordinates", to_enu());
	let (state, _) = question(once(&client, first.clone()).await, "origin");
	let response = once(
		&client,
		retry(
			&first,
			Some(&state),
			&[("origin", answer(ElicitationAction::Decline))],
		),
	)
	.await;
	assert!(error_text(&complete(response)).starts_with("origin: "));
}

#[tokio::test]
async fn a_retry_without_the_answer_is_asked_again() {
	let client = connect(no_service(), Era::Modern, asked_through_results()).await;
	let first = request("convert_coordinates", to_enu());
	let (state, _) = question(once(&client, first.clone()).await, "origin");
	let response = once(&client, retry(&first, Some(&state), &[])).await;
	question(response, "origin");
}

#[tokio::test]
async fn a_retry_whose_state_does_not_open_is_asked_again_and_its_answer_is_not_used() {
	// The service and the batch tools must not be reached: no answer is used.
	let client = connect(no_service(), Era::Modern, asked_through_results()).await;
	let first = request("convert_coordinates", to_enu());
	let (state, _) = question(once(&client, first.clone()).await, "origin");
	let answers = [("origin", accepted(origin()))];

	let mut tampered = state.clone().into_bytes();
	let middle = tampered.len() / 2;
	tampered[middle] = if tampered[middle] == b'A' { b'B' } else { b'A' };
	let tampered = String::from_utf8(tampered).expect("text");
	let response = once(&client, retry(&first, Some(&tampered), &answers)).await;
	let (fresh, _) = question(response, "origin");
	assert_ne!(fresh, tampered);

	let without_state = once(&client, retry(&first, None, &answers)).await;
	question(without_state, "origin");

	let elsewhere =
		json!({ "from": "llh", "to": "enu", "point": { "latitude": 0, "longitude": 0 } });
	let other_arguments = request("convert_coordinates", elsewhere);
	let response = once(&client, retry(&other_arguments, Some(&state), &answers)).await;
	question(response, "origin");

	let points =
		json!({ "from": "llh", "to": "enu", "points": [{ "latitude": 1, "longitude": 2 }] });
	let other_tool = request("convert_points", points);
	let response = once(&client, retry(&other_tool, Some(&state), &answers)).await;
	question(response, "origin");
}

#[tokio::test]
async fn an_expired_state_is_asked_again() {
	let codec = RequestStateCodec::try_new([7; 32]).expect("a key of 32 bytes");
	let states = RequestStates::new(codec, Duration::ZERO);
	let client = connect_with(
		no_service(),
		&unused_batches(),
		&states,
		Era::Modern,
		asked_through_results(),
	)
	.await;
	let first = request("convert_coordinates", to_enu());
	let (state, _) = question(once(&client, first.clone()).await, "origin");
	eventually("the state expires", || {
		states.open(
			&state,
			Flow::Origin,
			"convert_coordinates",
			&object(to_enu()),
		) == Err(Rejected::Expired)
	})
	.await;
	let response = once(
		&client,
		retry(&first, Some(&state), &[("origin", accepted(origin()))]),
	)
	.await;
	question(response, "origin");
}

#[tokio::test]
async fn a_deletion_is_confirmed_or_refused_through_the_retry() {
	for (answer, deleted) in [
		(accepted(json!({ "confirm": true })), true),
		(answer(ElicitationAction::Decline), false),
	] {
		let (service, deletions) = holding_the_tower();
		let client = Answering::new(Era::Modern, form_elicitation(), [answer]);
		let connected = connect(service, Era::Modern, client.clone()).await;
		// The client answers the input_required round and retries by itself.
		let result = call(
			&connected,
			"delete_place",
			json!({ "id": eiffel_tower().id }),
		)
		.await;
		assert_eq!(structured(&result), &deletion(deleted));
		assert_eq!(*deletions.lock().unwrap(), usize::from(deleted));
		assert_eq!(client.asked().len(), 1);
	}
}

/// A service whose batches become jobs, which it records.
fn creating_jobs() -> (
	Arc<dyn LocationService>,
	Arc<Mutex<Vec<BatchConversionRequest>>>,
) {
	let jobs = Arc::new(Mutex::new(Vec::new()));
	let created = Arc::clone(&jobs);
	let mut service = MockLocationService::new();
	service.expect_submit_batch().returning(move |request| {
		created.lock().unwrap().push(request.clone());
		Ok(job(request, JobStatus::Queued))
	});
	(Arc::new(service), jobs)
}

/// A client that declares form elicitation and the Tasks extension.
fn with_tasks() -> Answering {
	let capabilities = ClientCapabilities::builder()
		.enable_elicitation()
		.enable_tasks()
		.build();
	Answering::new(Era::Modern, capabilities, [])
}

/// File access whose every file holds one ENU point, and the count of its reads.
fn enu_file() -> (Batches, Arc<Mutex<usize>>) {
	let reads = Arc::new(Mutex::new(0));
	let counted = Arc::clone(&reads);
	let mut files = MockFileAccess::new();
	files.expect_read_points().returning(move |_, _| {
		*counted.lock().unwrap() += 1;
		Ok(FilePoints {
			points: SourcePoints::Enu(vec![EnuPoint {
				east: 1.0,
				north: 2.0,
				up: 3.0,
			}]),
			locations: vec![PointLocation::Line(2)],
		})
	});
	let batches = Batches {
		files: Arc::new(files),
		watcher: Arc::new(MockJobWatcher::new()),
		poll_interval: Duration::from_secs(1),
	};
	(batches, reads)
}

#[tokio::test]
async fn a_batch_creates_its_task_only_once_the_answer_is_in() {
	let (service, jobs) = creating_jobs();
	let client = connect(service, Era::Modern, with_tasks()).await;
	let points =
		json!({ "from": "llh", "to": "enu", "points": [{ "latitude": 1, "longitude": 2 }] });
	let first = request("convert_points", points);
	let (state, _) = question(once(&client, first.clone()).await, "origin");
	assert!(jobs.lock().unwrap().is_empty(), "no job before the answer");

	let response = once(
		&client,
		retry(&first, Some(&state), &[("origin", accepted(origin()))]),
	)
	.await;
	let CallToolResponse::Task(created) = response else {
		panic!("a task: {response:?}");
	};
	let jobs = jobs.lock().unwrap();
	assert_eq!(jobs.len(), 1);
	assert_eq!(jobs[0].origin, Some(ORIGIN));
	assert_eq!(created.task.task_id, job(&jobs[0], JobStatus::Queued).id);
}

#[tokio::test]
async fn a_file_call_that_names_enu_is_asked_before_the_file_is_read() {
	let (service, jobs) = creating_jobs();
	let (batches, reads) = enu_file();
	let client = connect_with(
		service,
		&batches,
		&request_states(),
		Era::Modern,
		with_tasks(),
	)
	.await;
	let first = request(
		"convert_file",
		json!({ "path": "offsets.csv", "from": "enu", "to": "llh" }),
	);
	let (state, _) = question(once(&client, first.clone()).await, "origin");
	assert_eq!(
		*reads.lock().unwrap(),
		0,
		"the file is not read before the answer"
	);

	let response = once(
		&client,
		retry(&first, Some(&state), &[("origin", accepted(origin()))]),
	)
	.await;
	assert!(
		matches!(response, CallToolResponse::Task(_)),
		"{response:?}"
	);
	assert_eq!(*reads.lock().unwrap(), 1);
	assert_eq!(jobs.lock().unwrap()[0].origin, Some(ORIGIN));
}

#[tokio::test]
async fn a_file_that_reveals_enu_is_asked_about_once_parsed_and_no_job_precedes_the_answer() {
	let (service, jobs) = creating_jobs();
	let (batches, reads) = enu_file();
	let client = connect_with(
		service,
		&batches,
		&request_states(),
		Era::Modern,
		with_tasks(),
	)
	.await;
	let first = request(
		"convert_file",
		json!({ "path": "offsets.csv", "to": "llh" }),
	);
	let (state, _) = question(once(&client, first.clone()).await, "origin");
	assert_eq!(*reads.lock().unwrap(), 1);
	assert!(jobs.lock().unwrap().is_empty(), "no job before the answer");

	let response = once(
		&client,
		retry(&first, Some(&state), &[("origin", accepted(origin()))]),
	)
	.await;
	assert!(
		matches!(response, CallToolResponse::Task(_)),
		"{response:?}"
	);
	assert_eq!(*reads.lock().unwrap(), 2);
	assert_eq!(jobs.lock().unwrap()[0].origin, Some(ORIGIN));
}

#[tokio::test]
async fn a_client_that_cannot_be_asked_gets_the_origin_error_and_deletes_without_a_question() {
	for capabilities in without_form_elicitation() {
		let (service, deletions) = holding_the_tower();
		let client = Answering::new(Era::Modern, capabilities.clone(), []);
		let connected = connect(service, Era::Modern, client.clone()).await;
		let response = once(&connected, request("convert_coordinates", to_enu())).await;
		assert_eq!(
			error_text(&complete(response)),
			"origin: required when `from` or `to` is `enu`, as the LLH point at the origin of the \
			 local tangent plane.",
			"{capabilities:?}"
		);
		let response = once(
			&connected,
			request("delete_place", json!({ "id": eiffel_tower().id })),
		)
		.await;
		assert_eq!(
			structured(&complete(response)),
			&deletion(true),
			"{capabilities:?}"
		);
		assert_eq!(*deletions.lock().unwrap(), 1);
		assert!(client.asked().is_empty(), "{capabilities:?}");
	}
}

fn object(value: Value) -> JsonObject {
	let Value::Object(object) = value else {
		panic!("an object: {value}");
	};
	object
}
