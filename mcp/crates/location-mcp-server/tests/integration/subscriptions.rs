//! Change notifications through a client of each era, with events from a fake feed: listen
//! streams on 2026-07-28, `resources/subscribe` on 2025-11-25.

#![expect(
	deprecated,
	reason = "resources/subscribe is the legacy path under test"
)]

use std::{
	future::ready,
	sync::{
		Arc,
		atomic::{AtomicBool, Ordering},
	},
};

use location_client::{
	events::{EventPayload, ServiceEvent},
	feed::{FeedSignal, FeedSubscription, MockEventFeed},
	places::Place,
	service::{LocationService, MockLocationService},
};
use location_mcp_server::{
	legacy::SessionState,
	subscriptions::{
		ListenerId, Listening, NotificationTarget, SessionId, SubscriptionHub,
		hub::{DELIVERY_TIMEOUT, InMemorySubscriptionHub},
		relay::EventRelay,
	},
};
use rmcp::{
	ClientHandler, RoleClient, ServiceError,
	model::{
		ClientConfig, ErrorCode, GetMeta, ResourceUpdatedNotificationParam, ServerNotification,
		SubscribeRequestParams, SubscriptionFilter, UnsubscribeRequestParams,
	},
	service::{MaybeSendFuture, NotificationContext, RunningService, Subscription},
};
use serde_json::{Value, json};
use tokio::{
	io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines, ReadHalf},
	sync::{broadcast, mpsc},
	time::Instant,
};

use crate::support::{
	Client, Era, connect_client, eventually, spawn_server, spawn_server_with_buffer, within,
};

const PLACE_ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";
const PLACE_URI: &str = "location://places/0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";
const FIRST_JOB_URI: &str = "location://jobs/0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91";
const SECOND_JOB_URI: &str = "location://jobs/0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a92";

fn louvre() -> Place {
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

/// Handlers on one shared hub, which a relay feeds from a fake feed the test drives.
struct Stage {
	hub: Arc<InMemorySubscriptionHub>,
	signals: broadcast::Sender<FeedSignal>,
}

impl Stage {
	fn new() -> Self {
		let hub = Arc::new(InMemorySubscriptionHub::default());
		let (signals, receiver) = broadcast::channel(16);
		let mut feed = MockEventFeed::new();
		feed.expect_subscribe()
			.return_once(move || FeedSubscription::new(receiver));
		EventRelay::new(Arc::clone(&hub) as Arc<dyn SubscriptionHub>).spawn(&feed);
		Self { hub, signals }
	}

	/// A client of `era` on a handler of its own, whose service is not called.
	async fn client(&self) -> Client {
		self.client_of(Era::Modern).await
	}

	async fn client_of(&self, era: Era) -> Client {
		connect_client(self.server(), era, era.client_config()).await
	}

	/// A legacy client that records the notifications it receives.
	async fn recording_client(
		&self,
	) -> (
		RunningService<RoleClient, Recorder>,
		mpsc::UnboundedReceiver<Received>,
	) {
		let (sender, receiver) = mpsc::unbounded_channel();
		let client = connect_client(self.server(), Era::Legacy, Recorder(sender)).await;
		(client, receiver)
	}

	fn server(&self) -> tokio::io::DuplexStream {
		spawn_server(
			&(Arc::new(MockLocationService::new()) as Arc<dyn LocationService>),
			&(Arc::clone(&self.hub) as Arc<dyn SubscriptionHub>),
		)
	}

	fn send(&self, signal: FeedSignal) {
		self.signals
			.send(signal)
			.expect("the relay follows the feed");
	}

	fn event(&self, payload: EventPayload) {
		self.send(FeedSignal::Event(ServiceEvent { id: 1, payload }));
	}

	/// Waits until a listener follows `uri`, so that an event is delivered live rather than
	/// replayed: rmcp acknowledges a stream before the handler adds it to the hub.
	async fn followed(&self, uri: &str) {
		eventually(uri, || {
			self.hub
				.subscribed_uris()
				.iter()
				.any(|followed| followed == uri)
		})
		.await;
	}
}

/// What a legacy client received.
#[derive(Debug, PartialEq, Eq)]
enum Received {
	ListChanged,
	Updated(String),
}

/// A 2025-11-25 client that passes the resource notifications it receives to the test.
struct Recorder(mpsc::UnboundedSender<Received>);

impl ClientHandler for Recorder {
	fn get_info(&self) -> ClientConfig {
		Era::Legacy.client_config()
	}

	fn on_resource_updated(
		&self,
		params: ResourceUpdatedNotificationParam,
		_context: NotificationContext<RoleClient>,
	) -> impl Future<Output = ()> + MaybeSendFuture + '_ {
		let _ = self.0.send(Received::Updated(params.uri));
		ready(())
	}

	fn on_resource_list_changed(
		&self,
		_context: NotificationContext<RoleClient>,
	) -> impl Future<Output = ()> + MaybeSendFuture + '_ {
		let _ = self.0.send(Received::ListChanged);
		ready(())
	}
}

async fn listen(client: &Client, filter: SubscriptionFilter) -> Subscription {
	within("listen", client.peer().listen(filter))
		.await
		.expect("an acknowledged stream")
}

async fn next(subscription: &mut Subscription) -> ServerNotification {
	let notification = within("a notification", subscription.next())
		.await
		.expect("a valid stream")
		.expect("an open stream");
	assert_eq!(
		notification.get_meta().subscription_id().as_ref(),
		Some(subscription.id()),
		"tagged with the subscription id"
	);
	notification
}

fn updated_uri(notification: &ServerNotification) -> &str {
	match notification {
		ServerNotification::ResourceUpdatedNotification(update) => &update.params.uri,
		other => panic!("expected an update, got {other:?}"),
	}
}

fn is_list_changed(notification: &ServerNotification) -> bool {
	matches!(
		notification,
		ServerNotification::ResourceListChangedNotification(_)
	)
}

/// The next JSON-RPC message a raw client reads.
async fn next_message(lines: &mut Lines<BufReader<ReadHalf<tokio::io::DuplexStream>>>) -> Value {
	let line = within("a message", lines.next_line())
		.await
		.expect("a readable stream")
		.expect("an open stream");
	serde_json::from_str(&line).expect("a JSON-RPC message")
}

async fn received(notifications: &mut mpsc::UnboundedReceiver<Received>) -> Received {
	within("a notification", notifications.recv())
		.await
		.expect("an open session")
}

#[tokio::test]
async fn a_listen_stream_is_acknowledged_with_what_the_server_honors() {
	let stage = Stage::new();
	let client = stage.client().await;
	let filter = SubscriptionFilter::builder()
		.resources_list_changed()
		.tools_list_changed()
		.resource_subscriptions([PLACE_URI, "file:///etc/hosts"])
		.build();
	let subscription = listen(&client, filter).await;
	let acknowledged = subscription.acknowledged();
	assert_eq!(acknowledged.resources_list_changed, Some(true));
	assert_eq!(acknowledged.tools_list_changed, None);
	assert_eq!(acknowledged.prompts_list_changed, None);
	assert_eq!(
		acknowledged.resource_subscriptions,
		Some(vec![PLACE_URI.to_owned()])
	);
}

#[tokio::test]
async fn a_listener_receives_updates_list_changes_and_both_after_a_reset() {
	let stage = Stage::new();
	let client = stage.client().await;
	let filter = SubscriptionFilter::builder()
		.resources_list_changed()
		.resource_subscription(PLACE_URI)
		.build();
	let mut subscription = listen(&client, filter).await;
	stage.followed(PLACE_URI).await;

	stage.event(EventPayload::PlaceUpdated(louvre()));
	assert_eq!(updated_uri(&next(&mut subscription).await), PLACE_URI);

	stage.event(EventPayload::PlaceCreated(louvre()));
	assert!(is_list_changed(&next(&mut subscription).await));

	stage.event(EventPayload::PlaceDeleted(louvre()));
	assert_eq!(updated_uri(&next(&mut subscription).await), PLACE_URI);
	assert!(is_list_changed(&next(&mut subscription).await));

	stage.send(FeedSignal::Reset);
	assert!(is_list_changed(&next(&mut subscription).await));
	assert_eq!(updated_uri(&next(&mut subscription).await), PLACE_URI);
}

/// A hub on which the place changes while rmcp acknowledges a stream: right after the handler
/// first takes the hub's position, before the stream is registered.
struct ChangingWhileAcknowledged(InMemorySubscriptionHub, AtomicBool);

impl SubscriptionHub for ChangingWhileAcknowledged {
	fn position(&self) -> u64 {
		let position = self.0.position();
		if !self.1.swap(true, Ordering::SeqCst) {
			self.0.updated(PLACE_URI);
		}
		position
	}

	fn add_listener(
		&self,
		target: Arc<dyn NotificationTarget>,
		filter: &SubscriptionFilter,
		since: u64,
	) -> Listening {
		self.0.add_listener(target, filter, since)
	}

	fn remove_listener(&self, id: ListenerId) {
		self.0.remove_listener(id);
	}

	fn open_session(&self, target: Arc<dyn NotificationTarget>, state: SessionState) -> SessionId {
		self.0.open_session(target, state)
	}

	fn close_session(&self, id: SessionId) {
		self.0.close_session(id);
	}

	fn session_state(&self, id: SessionId) -> Option<SessionState> {
		self.0.session_state(id)
	}

	fn subscribe(&self, session: SessionId, uri: &str) {
		self.0.subscribe(session, uri);
	}

	fn unsubscribe(&self, session: SessionId, uri: &str) {
		self.0.unsubscribe(session, uri);
	}

	fn subscribed_uris(&self) -> Vec<String> {
		self.0.subscribed_uris()
	}

	fn list_changed(&self) {
		self.0.list_changed();
	}

	fn updated(&self, uri: &str) {
		self.0.updated(uri);
	}

	fn feed_changed(&self, connected: bool) {
		self.0.feed_changed(connected);
	}
}

#[tokio::test]
async fn a_change_while_a_stream_is_acknowledged_reaches_it() {
	let hub: Arc<dyn SubscriptionHub> = Arc::new(ChangingWhileAcknowledged(
		InMemorySubscriptionHub::default(),
		AtomicBool::new(false),
	));
	let server = spawn_server(
		&(Arc::new(MockLocationService::new()) as Arc<dyn LocationService>),
		&hub,
	);
	let client = connect_client(server, Era::Modern, Era::Modern.client_config()).await;
	let filter = SubscriptionFilter::builder()
		.resource_subscription(PLACE_URI)
		.build();
	let mut subscription = listen(&client, filter).await;
	assert_eq!(updated_uri(&next(&mut subscription).await), PLACE_URI);
}

#[tokio::test]
async fn every_listener_of_a_uri_receives_its_update() {
	let stage = Stage::new();
	let (first, second) = (stage.client().await, stage.client().await);
	// Each stream also follows a job of its own, which tells when both are in the hub.
	let filter = |job: &str| {
		SubscriptionFilter::builder()
			.resource_subscriptions([PLACE_URI, job])
			.build()
	};
	let mut streams = [
		listen(&first, filter(FIRST_JOB_URI)).await,
		listen(&second, filter(SECOND_JOB_URI)).await,
	];
	stage.followed(FIRST_JOB_URI).await;
	stage.followed(SECOND_JOB_URI).await;
	stage.event(EventPayload::PlaceUpdated(louvre()));
	for stream in &mut streams {
		assert_eq!(updated_uri(&next(stream).await), PLACE_URI);
	}
}

/// Under paused time: the delivery timeout passes without a real wait.
#[tokio::test(start_paused = true)]
async fn a_stalled_listener_has_its_stream_ended_and_the_others_keep_receiving() {
	let stage = Stage::new();
	// A raw client on a 64-byte pipe that stops reading after the acknowledgement, so the
	// server cannot finish writing the next notification to it.
	let (reader, mut writer) = tokio::io::split(spawn_server_with_buffer(
		&(Arc::new(MockLocationService::new()) as Arc<dyn LocationService>),
		&(Arc::clone(&stage.hub) as Arc<dyn SubscriptionHub>),
		64,
	));
	let mut stalled = BufReader::new(reader).lines();
	let request = json!({
		"jsonrpc": "2.0",
		"id": 1,
		"method": "subscriptions/listen",
		"params": {
			"_meta": {
				"io.modelcontextprotocol/protocolVersion": "2026-07-28",
				"io.modelcontextprotocol/clientInfo": { "name": "test", "version": "0" },
				"io.modelcontextprotocol/clientCapabilities": {},
			},
			"notifications": { "resourceSubscriptions": [PLACE_URI, FIRST_JOB_URI] },
		},
	});
	within(
		"listen",
		writer.write_all(format!("{request}\n").as_bytes()),
	)
	.await
	.expect("a written request");
	let acknowledgement = next_message(&mut stalled).await;
	assert_eq!(
		acknowledgement["method"], "notifications/subscriptions/acknowledged",
		"{acknowledgement}"
	);
	let other = stage.client().await;
	let filter = SubscriptionFilter::builder()
		.resource_subscriptions([PLACE_URI, SECOND_JOB_URI])
		.build();
	let mut stream = listen(&other, filter).await;
	stage.followed(FIRST_JOB_URI).await;
	stage.followed(SECOND_JOB_URI).await;

	let started = Instant::now();
	stage.event(EventPayload::PlaceUpdated(louvre()));
	assert_eq!(updated_uri(&next(&mut stream).await), PLACE_URI);
	// The stalled stream holds up nobody: the next change reaches the other listener at once too.
	stage.event(EventPayload::PlaceUpdated(louvre()));
	assert_eq!(updated_uri(&next(&mut stream).await), PLACE_URI);
	assert!(started.elapsed() < DELIVERY_TIMEOUT);
	eventually("the stalled stream leaves the hub", || {
		!stage
			.hub
			.subscribed_uris()
			.iter()
			.any(|uri| uri == FIRST_JOB_URI)
	})
	.await;

	// Reading again lets the server finish the notification it was writing; the stream then
	// ends with the result of `subscriptions/listen`.
	let result = loop {
		let message = next_message(&mut stalled).await;
		if message.get("id").is_some() {
			break message;
		}
		assert_eq!(
			message["method"], "notifications/resources/updated",
			"{message}"
		);
	};
	assert_eq!(result["id"], 1, "{result}");
	assert_eq!(result["result"]["resultType"], "complete", "{result}");
	assert_eq!(
		result["result"]["_meta"]["io.modelcontextprotocol/subscriptionId"], 1,
		"{result}"
	);
}

#[tokio::test]
async fn a_cancelled_stream_leaves_the_hub() {
	let stage = Stage::new();
	let client = stage.client().await;
	let filter = SubscriptionFilter::builder()
		.resource_subscription(PLACE_URI)
		.build();
	let mut subscription = listen(&client, filter).await;
	stage.followed(PLACE_URI).await;
	within("cancel", subscription.cancel())
		.await
		.expect("cancelled");
	eventually("the stream leaves the hub", || {
		stage.hub.subscribed_uris().is_empty()
	})
	.await;
}

#[tokio::test]
async fn a_session_receives_updates_of_what_it_subscribed_to() {
	let stage = Stage::new();
	let (client, mut notifications) = stage.recording_client().await;
	within(
		"subscribe",
		client.subscribe(SubscribeRequestParams::new(PLACE_URI)),
	)
	.await
	.expect("subscribed");
	stage.event(EventPayload::PlaceUpdated(louvre()));
	assert_eq!(
		received(&mut notifications).await,
		Received::Updated(PLACE_URI.to_owned())
	);
}

#[tokio::test]
async fn a_session_subscribed_to_nothing_receives_list_changes_only() {
	let stage = Stage::new();
	// The session joins the hub during the handshake, before the client is connected.
	let (_client, mut notifications) = stage.recording_client().await;
	stage.event(EventPayload::PlaceCreated(louvre()));
	assert_eq!(received(&mut notifications).await, Received::ListChanged);
	// Notifications arrive in order: an update for the first two events would come before the
	// list change of the third.
	stage.event(EventPayload::PlaceUpdated(louvre()));
	stage.event(EventPayload::PlaceCreated(louvre()));
	assert_eq!(received(&mut notifications).await, Received::ListChanged);
}

#[tokio::test]
async fn an_unsubscribed_uri_is_no_longer_updated() {
	let stage = Stage::new();
	let (client, mut notifications) = stage.recording_client().await;
	within(
		"subscribe",
		client.subscribe(SubscribeRequestParams::new(PLACE_URI)),
	)
	.await
	.expect("subscribed");
	within(
		"unsubscribe",
		client.unsubscribe(UnsubscribeRequestParams::new(PLACE_URI)),
	)
	.await
	.expect("unsubscribed");
	stage.event(EventPayload::PlaceUpdated(louvre()));
	stage.event(EventPayload::PlaceCreated(louvre()));
	assert_eq!(received(&mut notifications).await, Received::ListChanged);
}

#[tokio::test]
async fn a_closed_session_leaves_the_hub() {
	let stage = Stage::new();
	let (client, _notifications) = stage.recording_client().await;
	within(
		"subscribe",
		client.subscribe(SubscribeRequestParams::new(PLACE_URI)),
	)
	.await
	.expect("subscribed");
	assert_eq!(stage.hub.subscribed_uris(), [PLACE_URI]);
	client.cancel().await.expect("closed");
	eventually("the session leaves the hub", || {
		stage.hub.subscribed_uris().is_empty()
	})
	.await;
}

#[tokio::test]
async fn a_session_cannot_subscribe_outside_the_templates() {
	let stage = Stage::new();
	let client = stage.client_of(Era::Legacy).await;
	let outcome = within(
		"subscribe",
		client.subscribe(SubscribeRequestParams::new("file:///etc/hosts")),
	)
	.await;
	let Err(ServiceError::McpError(error)) = outcome else {
		panic!("expected a protocol error, got {outcome:?}");
	};
	assert_eq!(error.code, ErrorCode::RESOURCE_NOT_FOUND);
	assert_eq!(stage.hub.subscribed_uris(), Vec::<String>::new());
}
