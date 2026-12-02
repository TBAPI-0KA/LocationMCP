//! The mapping of the feed's signals onto a mocked hub.

use std::sync::Arc;

use location_client::{
	coordinates::Frame,
	events::{EventPayload, ServiceEvent},
	feed::{FeedSignal, FeedSubscription, MockEventFeed},
	jobs::{Job, JobStatus},
	places::Place,
};
use location_mcp_server::subscriptions::{MockSubscriptionHub, relay::EventRelay};
use mockall::{Sequence, predicate::eq};
use tokio::sync::broadcast;

use super::{JOB_URI, PLACE_URI, RESULT_URI};

const PLACE_ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";
const JOB_ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91";

fn place() -> Place {
	Place {
		id: PLACE_ID.to_owned(),
		name: "Louvre".to_owned(),
		description: None,
		latitude: 48.8606,
		longitude: 2.3376,
		height: 0.0,
		tags: Vec::new(),
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:53.589Z".to_owned(),
	}
}

fn job(status: JobStatus) -> Job {
	Job {
		id: JOB_ID.to_owned(),
		status,
		from: Frame::Llh,
		to: Frame::Ecef,
		origin: None,
		total: 10,
		processed: 10,
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:54.000Z".to_owned(),
		started_at: None,
		finished_at: None,
		error: None,
	}
}

fn event(payload: EventPayload) -> FeedSignal {
	FeedSignal::Event(ServiceEvent { id: 7, payload })
}

/// A hub that expects exactly `uris` updated, in order, and `list_changes` list changes after them.
fn expecting(uris: &[&'static str], list_changes: usize) -> MockSubscriptionHub {
	let mut hub = MockSubscriptionHub::new();
	let mut order = Sequence::new();
	for &uri in uris {
		hub.expect_updated()
			.withf(move |updated| updated == uri)
			.times(1)
			.in_sequence(&mut order)
			.return_const(());
	}
	hub.expect_list_changed()
		.times(list_changes)
		.in_sequence(&mut order)
		.return_const(());
	hub
}

fn relay(hub: MockSubscriptionHub, signal: &FeedSignal) {
	EventRelay::new(Arc::new(hub)).relay(signal);
}

#[test]
fn a_created_place_changes_the_list() {
	relay(
		expecting(&[], 1),
		&event(EventPayload::PlaceCreated(place())),
	);
}

#[test]
fn an_updated_place_updates_its_uri() {
	relay(
		expecting(&[PLACE_URI], 0),
		&event(EventPayload::PlaceUpdated(place())),
	);
}

#[test]
fn a_deleted_place_updates_its_uri_then_changes_the_list() {
	relay(
		expecting(&[PLACE_URI], 1),
		&event(EventPayload::PlaceDeleted(place())),
	);
}

#[test]
fn job_progress_failure_and_cancellation_update_the_job() {
	for payload in [
		EventPayload::JobProgress(job(JobStatus::Running)),
		EventPayload::JobFailed(job(JobStatus::Failed)),
		EventPayload::JobCancelled(job(JobStatus::Cancelled)),
	] {
		relay(expecting(&[JOB_URI], 0), &event(payload));
	}
}

#[test]
fn a_completed_job_updates_the_job_and_its_result() {
	relay(
		expecting(&[JOB_URI, RESULT_URI], 0),
		&event(EventPayload::JobCompleted(job(JobStatus::Completed))),
	);
}

#[test]
fn a_reset_changes_the_list_then_updates_every_followed_uri() {
	let mut hub = MockSubscriptionHub::new();
	let mut order = Sequence::new();
	hub.expect_list_changed()
		.times(1)
		.in_sequence(&mut order)
		.return_const(());
	hub.expect_subscribed_uris()
		.times(1)
		.in_sequence(&mut order)
		.returning(|| vec![JOB_URI.to_owned(), PLACE_URI.to_owned()]);
	for uri in [JOB_URI, PLACE_URI] {
		hub.expect_updated()
			.withf(move |updated| updated == uri)
			.times(1)
			.in_sequence(&mut order)
			.return_const(());
	}
	relay(hub, &FeedSignal::Reset);
}

#[test]
fn the_connection_state_goes_to_the_legacy_sessions_logs_only() {
	for (signal, connected) in [
		(FeedSignal::Connected, true),
		(FeedSignal::Disconnected, false),
	] {
		// Only this expectation: a notification would fail the test.
		let mut hub = MockSubscriptionHub::new();
		hub.expect_feed_changed()
			.with(eq(connected))
			.times(1)
			.return_const(());
		relay(hub, &signal);
	}
}

#[tokio::test]
async fn a_spawned_relay_follows_the_feed_until_it_stops() {
	let (signals, receiver) = broadcast::channel(16);
	let mut feed = MockEventFeed::new();
	feed.expect_subscribe()
		.times(1)
		.return_once(move || FeedSubscription::new(receiver));
	let relay = EventRelay::new(Arc::new(expecting(&[PLACE_URI], 1))).spawn(&feed);
	signals
		.send(event(EventPayload::PlaceDeleted(place())))
		.expect("a subscriber");
	drop(signals);
	relay.await.expect("the relay ends with the feed");
}
