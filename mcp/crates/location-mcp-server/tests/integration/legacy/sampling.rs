//! `describe_place`: offered to legacy clients that declared sampling, and to no other client.

use std::sync::{Arc, Mutex};

use location_client::{
	places::{Place, PlacePatch},
	service::{LocationService, MockLocationService},
};
use location_mcp_server::{
	legacy::sampling::REFUSED,
	subscriptions::{SubscriptionHub, hub::InMemorySubscriptionHub},
};
use rmcp::model::{ClientCapabilities, CreateMessageResult, ErrorCode, SamplingMessage};
use serde_json::json;

use super::{Client, Recorder, connect, sampling_and_roots};
use crate::support::{Era, call, error_text, structured, try_call, unused_batches, within};

const ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";
const SENTENCE: &str = "The Eiffel Tower is a wrought-iron lattice tower on the Champ de Mars in \
	Paris.";

fn tower(description: Option<&str>) -> Place {
	Place {
		id: ID.to_owned(),
		name: "Eiffel Tower".to_owned(),
		description: description.map(str::to_owned),
		latitude: 48.8584,
		longitude: 2.2945,
		height: 0.0,
		tags: Vec::new(),
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:53.589Z".to_owned(),
	}
}

/// A service that holds the Eiffel Tower and records the changes made to it.
fn holding() -> (Arc<dyn LocationService>, Arc<Mutex<Vec<PlacePatch>>>) {
	let patches = Arc::new(Mutex::new(Vec::new()));
	let recorded = Arc::clone(&patches);
	let mut service = MockLocationService::new();
	service.expect_get_place().returning(|_| Ok(tower(None)));
	service.expect_update_place().returning(move |_, patch| {
		recorded.lock().unwrap().push(patch.clone());
		Ok(tower(Some(SENTENCE)))
	});
	(Arc::new(service), patches)
}

async fn connected(service: &Arc<dyn LocationService>, era: Era, recorder: &Recorder) -> Client {
	let hub: Arc<dyn SubscriptionHub> = Arc::new(InMemorySubscriptionHub::default());
	connect(service, &hub, &unused_batches(), era, recorder.clone()).await
}

fn sampling() -> ClientCapabilities {
	ClientCapabilities::builder().enable_sampling().build()
}

async fn listed(client: &Client) -> bool {
	within("list tools", client.list_all_tools())
		.await
		.expect("the listing")
		.iter()
		.any(|tool| tool.name == "describe_place")
}

#[tokio::test]
async fn the_models_sentence_is_stored_as_the_description() {
	let (service, patches) = holding();
	let recorder = Recorder::new(Era::Legacy, sampling());
	recorder.answer(CreateMessageResult::new(
		SamplingMessage::assistant_text(SENTENCE),
		"test-model".to_owned(),
	));
	let client = connected(&service, Era::Legacy, &recorder).await;
	assert!(listed(&client).await);
	let result = call(&client, "describe_place", json!({ "id": ID })).await;
	assert_eq!(structured(&result)["description"], SENTENCE);
	assert_eq!(recorder.sampled(), 1);
	assert_eq!(
		*patches.lock().unwrap(),
		[PlacePatch {
			description: Some(Some(SENTENCE.to_owned())),
			..PlacePatch::default()
		}]
	);
}

#[tokio::test]
async fn a_refused_request_stores_nothing() {
	let (service, patches) = holding();
	// The recorder has no answer: its user refuses.
	let recorder = Recorder::new(Era::Legacy, sampling());
	let client = connected(&service, Era::Legacy, &recorder).await;
	let result = call(&client, "describe_place", json!({ "id": ID })).await;
	assert_eq!(error_text(&result), REFUSED);
	assert_eq!(recorder.sampled(), 1);
	assert_eq!(*patches.lock().unwrap(), []);
}

#[tokio::test]
async fn no_other_client_is_offered_the_tool_or_asked_to_sample() {
	for (era, capabilities) in [
		(Era::Legacy, ClientCapabilities::default()),
		(
			Era::Legacy,
			ClientCapabilities::builder().enable_roots().build(),
		),
		(Era::Modern, sampling()),
		(Era::Modern, sampling_and_roots()),
	] {
		let (service, patches) = holding();
		let recorder = Recorder::new(era, capabilities.clone());
		let client = connected(&service, era, &recorder).await;
		assert!(!listed(&client).await, "{era:?} {capabilities:?}");
		let error = try_call(&client, "describe_place", json!({ "id": ID }))
			.await
			.expect_err("an unknown tool");
		assert_eq!(error.code, ErrorCode::INVALID_PARAMS, "{era:?}");
		assert_eq!(recorder.sampled(), 0);
		assert_eq!(*patches.lock().unwrap(), []);
	}
}
