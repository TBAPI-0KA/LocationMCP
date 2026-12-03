// `resources/subscribe` is built on rmcp's deprecated API, and so are its tests.
#![allow(deprecated)]

use std::{
	sync::{Arc, Mutex},
	time::Duration,
};

use futures::{StreamExt, channel::mpsc};
use location_demo::{
	connection::{Listening, MockConnection, Transport},
	session::Outcome,
	subscriptions::{LISTENING_AGAIN, Subscriptions},
};
use mockall::Sequence;
use rmcp::{
	ServiceError,
	model::{
		ErrorData, ProtocolVersion, ResourceListChangedNotification, ResourceUpdatedNotification,
		ResourceUpdatedNotificationParam, ServerCapabilities, ServerNotification, ServerPeerInfo,
		SubscriptionFilter,
	},
};

use crate::{Printed, output, scripted_terminal};

const FIRST: &str = "location://places/p1";
const SECOND: &str = "location://places/p2";

/// The streams a test opened, in order: the sender of each, which closes when the host cancels
/// the stream, and the filter it was opened with.
type Streams = Arc<
	Mutex<
		Vec<(
			mpsc::UnboundedSender<ServerNotification>,
			SubscriptionFilter,
		)>,
	>,
>;

fn connection(version: ProtocolVersion) -> MockConnection {
	let mut connection = MockConnection::new();
	connection
		.expect_server()
		.returning(move || ServerPeerInfo::new(version.clone(), ServerCapabilities::default()));
	connection.expect_transport().return_const(Transport::Http);
	connection
}

fn subscriptions(connection: MockConnection) -> (Subscriptions, Printed) {
	let (terminal, printed) = scripted_terminal(&[]);
	(
		Subscriptions::new(Arc::new(connection), Arc::new(terminal)),
		printed,
	)
}

/// A stream the server acknowledges as asked for, recorded in `streams`.
fn acknowledged(streams: &Streams, filter: SubscriptionFilter) -> Listening {
	let (sender, notifications) = mpsc::unbounded();
	streams.lock().unwrap().push((sender, filter.clone()));
	Listening {
		acknowledged: filter,
		notifications: notifications.boxed(),
	}
}

fn filter(uris: &[&str]) -> SubscriptionFilter {
	let filter = SubscriptionFilter::builder().resources_list_changed();
	if uris.is_empty() {
		filter.build()
	} else {
		filter.resource_subscriptions(uris.iter().copied()).build()
	}
}

/// Whether the stream opened `index`th has been cancelled.
fn cancelled(streams: &Streams, index: usize) -> bool {
	streams.lock().unwrap()[index].0.is_closed()
}

fn updated(uri: &str) -> ServerNotification {
	ServerNotification::ResourceUpdatedNotification(ResourceUpdatedNotification::new(
		ResourceUpdatedNotificationParam::new(uri),
	))
}

fn list_changed() -> ServerNotification {
	ServerNotification::ResourceListChangedNotification(ResourceListChangedNotification::default())
}

fn send(streams: &Streams, index: usize, notification: ServerNotification) {
	streams.lock().unwrap()[index]
		.0
		.unbounded_send(notification)
		.expect("an open stream");
}

/// Waits until `condition` holds, for at most five seconds.
async fn until(condition: impl Fn() -> bool) {
	tokio::time::timeout(Duration::from_secs(5), async {
		while !condition() {
			tokio::task::yield_now().await;
		}
	})
	.await
	.expect("the condition holds within five seconds");
}

#[tokio::test]
async fn the_stream_opens_with_the_list_changes_and_prints_them() {
	let streams = Streams::default();
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	let opened = Arc::clone(&streams);
	connection
		.expect_listen()
		.withf(|asked| *asked == filter(&[]))
		.times(1)
		.returning(move |asked| Ok(acknowledged(&opened, asked)));
	let (subscriptions, printed) = subscriptions(connection);
	assert_eq!(subscriptions.listen().await, Outcome::Succeeded);
	send(&streams, 0, list_changed());
	until(|| output(&printed) == "changed: the resource list").await;
	subscriptions.close().await;
	assert!(cancelled(&streams, 0));
}

#[tokio::test]
async fn a_new_stream_opens_before_the_old_one_is_cancelled() {
	let streams = Streams::default();
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	let mut sequence = Sequence::new();
	for (index, uris) in [&[][..], &[FIRST], &[FIRST, SECOND]]
		.into_iter()
		.enumerate()
	{
		let opened = Arc::clone(&streams);
		connection
			.expect_listen()
			.withf(move |asked| *asked == filter(uris))
			.times(1)
			.in_sequence(&mut sequence)
			.returning(move |asked| {
				if index > 0 {
					assert!(
						!cancelled(&opened, index - 1),
						"the old stream is still open"
					);
				}
				Ok(acknowledged(&opened, asked))
			});
	}
	let (subscriptions, printed) = subscriptions(connection);
	assert_eq!(subscriptions.listen().await, Outcome::Succeeded);
	assert_eq!(subscriptions.subscribe(FIRST).await, Outcome::Succeeded);
	until(|| cancelled(&streams, 0)).await;
	assert_eq!(subscriptions.subscribe(SECOND).await, Outcome::Succeeded);
	until(|| cancelled(&streams, 1)).await;
	send(&streams, 2, updated(SECOND));
	until(|| output(&printed).ends_with(&format!("changed: {SECOND}"))).await;
	assert!(
		output(&printed).starts_with(&format!("Subscribed to {FIRST}.\nSubscribed to {SECOND}."))
	);
	subscriptions.close().await;
}

#[tokio::test]
async fn unsubscribe_opens_a_stream_without_the_uri() {
	let streams = Streams::default();
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	let mut sequence = Sequence::new();
	for uris in [&[FIRST][..], &[]] {
		let opened = Arc::clone(&streams);
		connection
			.expect_listen()
			.withf(move |asked| *asked == filter(uris))
			.times(1)
			.in_sequence(&mut sequence)
			.returning(move |asked| Ok(acknowledged(&opened, asked)));
	}
	let (subscriptions, printed) = subscriptions(connection);
	assert_eq!(subscriptions.subscribe(FIRST).await, Outcome::Succeeded);
	assert_eq!(subscriptions.unsubscribe(FIRST).await, Outcome::Succeeded);
	until(|| cancelled(&streams, 0)).await;
	assert!(output(&printed).ends_with(&format!("Unsubscribed from {FIRST}.")));
	subscriptions.close().await;
}

#[tokio::test]
async fn a_stream_the_server_ends_is_opened_again_with_the_same_set() {
	let streams = Streams::default();
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	let opened = Arc::clone(&streams);
	connection
		.expect_listen()
		.withf(|asked| *asked == filter(&[FIRST]))
		.times(2)
		.returning(move |asked| Ok(acknowledged(&opened, asked)));
	let (subscriptions, printed) = subscriptions(connection);
	assert_eq!(subscriptions.subscribe(FIRST).await, Outcome::Succeeded);
	// The server ends the stream.
	streams.lock().unwrap()[0].0.close_channel();
	until(|| streams.lock().unwrap().len() == 2).await;
	send(&streams, 1, updated(FIRST));
	until(|| output(&printed).ends_with(&format!("changed: {FIRST}"))).await;
	assert_eq!(
		output(&printed),
		format!("Subscribed to {FIRST}.\n{LISTENING_AGAIN}\nchanged: {FIRST}")
	);
	subscriptions.close().await;
}

#[tokio::test]
async fn a_uri_the_server_does_not_follow_stays_out_and_the_stream_goes_on() {
	let streams = Streams::default();
	let mut connection = connection(ProtocolVersion::V_2026_07_28);
	let mut sequence = Sequence::new();
	let opened = Arc::clone(&streams);
	connection
		.expect_listen()
		.times(1)
		.in_sequence(&mut sequence)
		.returning(move |asked| Ok(acknowledged(&opened, asked)));
	let opened = Arc::clone(&streams);
	connection
		.expect_listen()
		.withf(|asked| *asked == filter(&["nowhere://x"]))
		.times(1)
		.in_sequence(&mut sequence)
		.returning(move |_| Ok(acknowledged(&opened, filter(&[]))));
	let (subscriptions, printed) = subscriptions(connection);
	assert_eq!(subscriptions.listen().await, Outcome::Succeeded);
	assert_eq!(
		subscriptions.subscribe("nowhere://x").await,
		Outcome::Failed
	);
	assert_eq!(output(&printed), "The server does not follow nowhere://x.");
	until(|| cancelled(&streams, 1)).await;
	assert!(!cancelled(&streams, 0));
	subscriptions.close().await;
}

#[tokio::test]
async fn on_2025_11_25_subscribe_and_unsubscribe_send_their_requests() {
	let mut connection = connection(ProtocolVersion::V_2025_11_25);
	let mut sequence = Sequence::new();
	connection
		.expect_subscribe()
		.withf(|uri| uri == FIRST)
		.times(1)
		.in_sequence(&mut sequence)
		.returning(|_| Ok(()));
	connection
		.expect_unsubscribe()
		.withf(|uri| uri == FIRST)
		.times(1)
		.in_sequence(&mut sequence)
		.returning(|_| Ok(()));
	// No `listen` expectation: the mock fails the test if a stream is opened.
	let (subscriptions, printed) = subscriptions(connection);
	assert_eq!(subscriptions.listen().await, Outcome::Succeeded);
	assert_eq!(subscriptions.subscribe(FIRST).await, Outcome::Succeeded);
	assert_eq!(subscriptions.unsubscribe(FIRST).await, Outcome::Succeeded);
	assert_eq!(
		output(&printed),
		format!("Subscribed to {FIRST}.\nUnsubscribed from {FIRST}.")
	);
}

#[tokio::test]
async fn a_uri_already_followed_or_not_followed_sends_nothing() {
	let mut connection = connection(ProtocolVersion::V_2025_11_25);
	connection
		.expect_subscribe()
		.withf(|uri| uri == FIRST)
		.times(1)
		.returning(|_| Ok(()));
	let (subscriptions, printed) = subscriptions(connection);
	assert_eq!(subscriptions.subscribe(FIRST).await, Outcome::Succeeded);
	assert_eq!(subscriptions.subscribe(FIRST).await, Outcome::Failed);
	assert_eq!(subscriptions.unsubscribe(SECOND).await, Outcome::Failed);
	assert_eq!(
		output(&printed),
		format!(
			"Subscribed to {FIRST}.\n\
			 Already subscribed to {FIRST}; nothing was sent.\n\
			 Not subscribed to {SECOND}; nothing was sent."
		)
	);
}

#[tokio::test]
async fn a_uri_the_server_refuses_prints_the_error_and_stays_out() {
	let mut connection = connection(ProtocolVersion::V_2025_11_25);
	connection.expect_subscribe().times(2).returning(|_| {
		Err(ServiceError::McpError(ErrorData::invalid_params(
			"Unknown resource",
			None,
		)))
	});
	let (subscriptions, printed) = subscriptions(connection);
	assert_eq!(
		subscriptions.subscribe("nowhere://x").await,
		Outcome::Failed
	);
	// Not followed, so asked again.
	assert_eq!(
		subscriptions.subscribe("nowhere://x").await,
		Outcome::Failed
	);
	assert_eq!(
		output(&printed),
		"error -32602: Unknown resource\nerror -32602: Unknown resource"
	);
}
