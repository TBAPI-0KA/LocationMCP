//! 2025-11-25: the questions arrive as `elicitation/create` requests during the call.

use std::{
	sync::{Arc, Mutex},
	time::Duration,
};

use location_client::{
	conversions::BatchConversionRequest,
	jobs::JobStatus,
	service::{LocationService, MockLocationService},
};
use location_mcp_server::{
	batch::{
		Batches,
		watcher::{MockJobWatcher, Outcome},
	},
	elicitation::forms,
	files::MockFileAccess,
};
use rmcp::model::{ElicitRequestParams, ElicitationAction};
use serde_json::json;

use super::{
	Answering, ORIGIN, accepted, answer, connect, connect_with, converting, deletion, eiffel_tower,
	form_elicitation, holding_the_tower, job, message, origin, to_enu, without_form_elicitation,
};
use crate::support::{Era, call, error_text, request_states, structured};

#[tokio::test]
async fn an_accepted_origin_is_the_origin_of_the_conversion() {
	let client = Answering::new(Era::Legacy, form_elicitation(), [accepted(origin())]);
	let connected = connect(converting(), Era::Legacy, client.clone()).await;
	let result = call(&connected, "convert_coordinates", to_enu()).await;
	assert_eq!(
		structured(&result),
		&json!({ "point": { "east": 3200.0, "north": 2400.0, "up": -1.2 } })
	);
	assert_eq!(
		client.asked(),
		[ElicitRequestParams::FormElicitationParams {
			meta: None,
			message: forms::origin().message,
			requested_schema: forms::origin().schema,
		}]
	);
}

#[tokio::test]
async fn a_declined_or_canceled_origin_names_origin_and_calls_no_service() {
	for action in [ElicitationAction::Decline, ElicitationAction::Cancel] {
		let client = Answering::new(Era::Legacy, form_elicitation(), [answer(action.clone())]);
		// The mock has no expectations: a call to the service would fail the test.
		let connected = connect(
			Arc::new(MockLocationService::new()),
			Era::Legacy,
			client.clone(),
		)
		.await;
		let result = call(&connected, "convert_coordinates", to_enu()).await;
		assert!(
			error_text(&result).starts_with("origin: "),
			"{action:?}: {result:?}"
		);
		assert_eq!(client.asked().len(), 1);
	}
}

#[tokio::test]
async fn an_answer_out_of_range_names_origin() {
	let answer = accepted(json!({ "latitude": 120, "longitude": 0 }));
	let client = Answering::new(Era::Legacy, form_elicitation(), [answer]);
	let connected = connect(Arc::new(MockLocationService::new()), Era::Legacy, client).await;
	let result = call(&connected, "convert_coordinates", to_enu()).await;
	assert!(error_text(&result).starts_with("origin: "), "{result:?}");
}

#[tokio::test]
async fn a_confirmed_deletion_deletes_the_place_and_answers_it() {
	let (service, deletions) = holding_the_tower();
	let client = Answering::new(
		Era::Legacy,
		form_elicitation(),
		[accepted(json!({ "confirm": true }))],
	);
	let connected = connect(service, Era::Legacy, client.clone()).await;
	let result = call(
		&connected,
		"delete_place",
		json!({ "id": eiffel_tower().id }),
	)
	.await;
	assert_eq!(structured(&result), &deletion(true));
	assert_eq!(*deletions.lock().unwrap(), 1);
	let asked = client.asked();
	assert!(message(&asked[0]).contains("`Eiffel Tower`"), "{asked:?}");
}

#[tokio::test]
async fn a_deletion_not_confirmed_deletes_nothing_and_is_no_error() {
	for answer in [
		answer(ElicitationAction::Decline),
		answer(ElicitationAction::Cancel),
		accepted(json!({ "confirm": false })),
	] {
		let (service, deletions) = holding_the_tower();
		let client = Answering::new(Era::Legacy, form_elicitation(), [answer.clone()]);
		let connected = connect(service, Era::Legacy, client).await;
		let result = call(
			&connected,
			"delete_place",
			json!({ "id": eiffel_tower().id }),
		)
		.await;
		assert_eq!(structured(&result), &deletion(false), "{answer:?}");
		assert_eq!(*deletions.lock().unwrap(), 0, "{answer:?}");
	}
}

#[tokio::test]
async fn a_batch_asks_before_its_job_is_created() {
	let requests = Arc::new(Mutex::new(Vec::<BatchConversionRequest>::new()));
	let followed = Arc::clone(&requests);
	let mut watcher = MockJobWatcher::new();
	watcher.expect_run().returning(move |request, _, _| {
		followed.lock().unwrap().push(request.clone());
		Ok(Outcome::Completed(job(request, JobStatus::Completed)))
	});
	let batches = Batches {
		files: Arc::new(MockFileAccess::new()),
		watcher: Arc::new(watcher),
		poll_interval: Duration::from_secs(1),
	};
	let point = json!({ "latitude": 48.8606, "longitude": 2.3376 });
	let arguments = json!({ "from": "llh", "to": "enu", "points": [point] });

	let declining = Answering::new(
		Era::Legacy,
		form_elicitation(),
		[answer(ElicitationAction::Decline)],
	);
	let service: Arc<dyn LocationService> = Arc::new(MockLocationService::new());
	let connected = connect_with(
		Arc::clone(&service),
		&batches,
		&request_states(),
		Era::Legacy,
		declining,
	)
	.await;
	let result = call(&connected, "convert_points", arguments.clone()).await;
	assert!(error_text(&result).starts_with("origin: "), "{result:?}");
	assert!(
		requests.lock().unwrap().is_empty(),
		"no job without an origin"
	);

	let accepting = Answering::new(Era::Legacy, form_elicitation(), [accepted(origin())]);
	let connected =
		connect_with(service, &batches, &request_states(), Era::Legacy, accepting).await;
	let result = call(&connected, "convert_points", arguments).await;
	assert_eq!(result.is_error, Some(false), "{result:?}");
	let requests = requests.lock().unwrap();
	assert_eq!(requests.len(), 1);
	assert_eq!(requests[0].origin, Some(ORIGIN));
}

#[tokio::test]
async fn a_client_that_cannot_be_asked_gets_the_origin_error_and_deletes_without_a_question() {
	for capabilities in without_form_elicitation() {
		let (service, deletions) = holding_the_tower();
		let client = Answering::new(Era::Legacy, capabilities.clone(), []);
		let connected = connect(service, Era::Legacy, client.clone()).await;
		let result = call(&connected, "convert_coordinates", to_enu()).await;
		assert_eq!(
			error_text(&result),
			"origin: required when `from` or `to` is `enu`, as the LLH point at the origin of the \
			 local tangent plane.",
			"{capabilities:?}"
		);
		let result = call(
			&connected,
			"delete_place",
			json!({ "id": eiffel_tower().id }),
		)
		.await;
		assert_eq!(structured(&result), &deletion(true), "{capabilities:?}");
		assert_eq!(*deletions.lock().unwrap(), 1);
		assert!(client.asked().is_empty(), "{capabilities:?}");
	}
}
