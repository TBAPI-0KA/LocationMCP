//! Log messages: per legacy session at its level, and never to a 2026-07-28 client.

use std::{sync::Arc, time::Duration};

use location_client::{
	error::ServiceError,
	feed::{FeedSignal, FeedSubscription, MockEventFeed},
	jobs::JobStatus,
	places::Place,
	service::{LocationService, MockLocationService},
};
use location_mcp_server::{
	batch::{
		Batches,
		watcher::{MockJobWatcher, Outcome},
	},
	files::MockFileAccess,
	legacy::logging::{FEED_CONNECTED, FEED_DISCONNECTED, PLACE_CREATED, SERVICE_UNAVAILABLE},
	subscriptions::{SubscriptionHub, hub::InMemorySubscriptionHub, relay::EventRelay},
};
use rmcp::model::{
	CallToolRequestParams, ClientCapabilities, LoggingLevel, RequestMetaObject,
	SetLevelRequestParams,
};
use serde_json::{Value, json};
use tokio::sync::broadcast;

use super::{Client, Recorder, connect, sampling_and_roots, settle};
use crate::{
	elicitation::job,
	support::{Era, call, eventually, within},
};

const ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";

fn tower() -> Place {
	Place {
		id: ID.to_owned(),
		name: "Eiffel Tower".to_owned(),
		description: None,
		latitude: 48.8584,
		longitude: 2.2945,
		height: 0.0,
		tags: Vec::new(),
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:53.589Z".to_owned(),
	}
}

/// A service that creates the Eiffel Tower, and cannot be reached for a listing.
fn service() -> Arc<dyn LocationService> {
	let mut service = MockLocationService::new();
	service.expect_create_place().returning(|_| Ok(tower()));
	service
		.expect_list_places()
		.returning(|_, _| Err(ServiceError::Unavailable));
	Arc::new(service)
}

/// Batches whose jobs complete at once.
fn batches() -> Batches {
	let mut watcher = MockJobWatcher::new();
	watcher
		.expect_run()
		.returning(|request, _, _| Ok(Outcome::Completed(job(request, JobStatus::Completed))));
	Batches {
		files: Arc::new(MockFileAccess::new()),
		watcher: Arc::new(watcher),
		poll_interval: Duration::from_secs(1),
	}
}

fn hub() -> Arc<dyn SubscriptionHub> {
	Arc::new(InMemorySubscriptionHub::default())
}

/// A client of `era`, without sampling or roots, connected to its own handler.
async fn connected(era: Era) -> (Client, Recorder) {
	let recorder = Recorder::new(era, ClientCapabilities::default());
	let client = connect(&service(), &hub(), &batches(), era, recorder.clone()).await;
	(client, recorder)
}

async fn set_level(client: &Client, level: LoggingLevel) {
	within(
		"set the level",
		client.peer().set_level(SetLevelRequestParams::new(level)),
	)
	.await
	.expect("the level is set");
}

fn create_place() -> Value {
	json!({ "name": "Eiffel Tower", "latitude": 48.8584, "longitude": 2.2945 })
}

fn info(text: &str) -> (LoggingLevel, String) {
	(LoggingLevel::Info, text.to_owned())
}

fn warning(text: &str) -> (LoggingLevel, String) {
	(LoggingLevel::Warning, text.to_owned())
}

#[tokio::test]
async fn a_new_session_is_told_of_a_place_change_but_not_of_tool_calls() {
	let (client, recorder) = connected(Era::Legacy).await;
	call(&client, "create_place", create_place()).await;
	settle(&client).await;
	assert_eq!(recorder.messages(), [info(PLACE_CREATED)]);
}

#[tokio::test]
async fn at_debug_a_tool_call_is_told_with_the_size_of_its_arguments_only() {
	let (client, recorder) = connected(Era::Legacy).await;
	set_level(&client, LoggingLevel::Debug).await;
	let arguments = create_place();
	call(&client, "create_place", arguments.clone()).await;
	settle(&client).await;
	let size = serde_json::to_vec(&arguments).unwrap().len();
	assert_eq!(
		recorder.messages(),
		[
			(
				LoggingLevel::Debug,
				format!("Tool call `create_place` with {size} bytes of arguments.")
			),
			info(PLACE_CREATED),
		]
	);
	for (_, text) in recorder.messages() {
		assert!(!text.contains("Eiffel"), "{text}");
	}
}

#[tokio::test]
async fn at_warning_a_place_change_is_not_told_and_an_outage_is() {
	let (client, recorder) = connected(Era::Legacy).await;
	set_level(&client, LoggingLevel::Warning).await;
	call(&client, "create_place", create_place()).await;
	let result = call(&client, "list_places", json!({})).await;
	assert_eq!(result.is_error, Some(true));
	settle(&client).await;
	assert_eq!(recorder.messages(), [warning(SERVICE_UNAVAILABLE)]);
}

#[tokio::test]
async fn a_place_change_is_told_to_the_session_that_made_it_only() {
	let (service, hub, batches) = (service(), hub(), batches());
	let maker = Recorder::new(Era::Legacy, ClientCapabilities::default());
	let other = Recorder::new(Era::Legacy, ClientCapabilities::default());
	let making = connect(&service, &hub, &batches, Era::Legacy, maker.clone()).await;
	let watching = connect(&service, &hub, &batches, Era::Legacy, other.clone()).await;
	call(&making, "create_place", create_place()).await;
	settle(&making).await;
	settle(&watching).await;
	assert_eq!(maker.messages(), [info(PLACE_CREATED)]);
	assert_eq!(other.messages(), []);
}

#[tokio::test]
async fn a_job_is_told_when_it_is_submitted_and_when_it_ends() {
	let (client, recorder) = connected(Era::Legacy).await;
	let point = json!({ "latitude": 48.8584, "longitude": 2.2945 });
	let arguments = json!({ "from": "llh", "to": "ecef", "points": [point, point, point] });
	let result = call(&client, "convert_points", arguments).await;
	assert_eq!(result.is_error, Some(false), "{result:?}");
	settle(&client).await;
	let messages = recorder.messages();
	assert_eq!(messages.len(), 2, "{messages:?}");
	assert_eq!(messages[0], info("Submitting a batch job of 3 points."));
	let (level, ended) = &messages[1];
	assert_eq!(*level, LoggingLevel::Info);
	assert!(
		ended.starts_with("The batch job of 3 points completed after ") && ended.ends_with(" ms."),
		"{ended}"
	);
}

#[tokio::test]
async fn the_event_feed_is_told_to_every_legacy_session() {
	let (service, hub, batches) = (service(), hub(), batches());
	let (signals, receiver) = broadcast::channel(16);
	let mut feed = MockEventFeed::new();
	feed.expect_subscribe()
		.return_once(move || FeedSubscription::new(receiver));
	let relay = EventRelay::new(Arc::clone(&hub)).spawn(&feed);
	let recorders = [
		Recorder::new(Era::Legacy, ClientCapabilities::default()),
		Recorder::new(Era::Legacy, ClientCapabilities::default()),
	];
	let mut clients = Vec::new();
	for recorder in &recorders {
		clients.push(connect(&service, &hub, &batches, Era::Legacy, recorder.clone()).await);
	}
	// One change at a time: a warning still waiting for a session would take the next state.
	signals.send(FeedSignal::Disconnected).expect("the relay");
	for recorder in &recorders {
		eventually("the first warning", || recorder.messages().len() == 1).await;
	}
	signals.send(FeedSignal::Connected).expect("the relay");
	for recorder in &recorders {
		eventually("both warnings", || recorder.messages().len() == 2).await;
		assert_eq!(
			recorder.messages(),
			[warning(FEED_DISCONNECTED), warning(FEED_CONNECTED)]
		);
	}
	drop(signals);
	within("the relay ends", relay)
		.await
		.expect("the relay ends with the feed");
}

#[tokio::test]
async fn a_modern_client_is_sent_no_log_message_whatever_its_log_level() {
	let recorder = Recorder::new(Era::Modern, sampling_and_roots());
	let client = connect(
		&service(),
		&hub(),
		&batches(),
		Era::Modern,
		recorder.clone(),
	)
	.await;
	let point = json!({ "latitude": 48.8584, "longitude": 2.2945 });
	for (name, arguments) in [
		("create_place", create_place()),
		("list_places", json!({})),
		(
			"convert_points",
			json!({ "from": "llh", "to": "ecef", "points": [point] }),
		),
	] {
		let Value::Object(arguments) = arguments else {
			unreachable!("tool arguments are objects");
		};
		let mut meta = RequestMetaObject::new();
		meta.set_log_level(LoggingLevel::Debug);
		let mut request = CallToolRequestParams::new(name).with_arguments(arguments);
		request.meta = Some(meta);
		within(name, client.call_tool(request))
			.await
			.unwrap_or_else(|error| panic!("{name}: {error}"));
	}
	settle(&client).await;
	assert_eq!(recorder.messages(), []);
	assert_eq!(recorder.sampled() + recorder.roots_asked(), 0);
}
