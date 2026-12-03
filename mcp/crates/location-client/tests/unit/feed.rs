//! The follower against a mocked connector, under paused time: waits cost no real time.

use std::{
	collections::VecDeque,
	sync::{Arc, Mutex},
	time::Duration,
};

use bytes::Bytes;
use futures::{StreamExt, channel::mpsc, stream};
use location_client::{
	error::ServiceError,
	events::{EventPayload, ServiceEvent},
	feed::{
		BROADCAST_CAPACITY, ByteStream, EventConnector, EventFeed, EventFollower, FeedSignal,
		FeedSubscription, MockEventConnector, RECONNECT_BACKOFF_INITIAL, RECONNECT_BACKOFF_MAX,
		STALL_TIMEOUT,
	},
};
use tokio::{
	sync::mpsc::{UnboundedReceiver, unbounded_channel},
	time::Instant,
};
use tokio_util::sync::CancellationToken;

const PLACE: &str = r#"{"id":"0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90","name":"Eiffel Tower","latitude":48.8584,"longitude":2.2945,"height":330,"tags":[],"createdAt":"2026-03-14T09:26:53.589Z","updatedAt":"2026-03-14T09:26:53.589Z"}"#;
const JOB: &str = r#"{"id":"0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91","status":"running","from":"llh","to":"ecef","total":10,"processed":4,"createdAt":"2026-03-14T09:26:53.589Z","updatedAt":"2026-03-14T09:26:54.000Z"}"#;
const HEARTBEAT: &str = ": heartbeat\n\n";
/// Virtual time: a missing signal fails the test instead of hanging it.
const DEADLINE: Duration = Duration::from_secs(3600);

/// One call of the connector: the id it was given, and when.
struct Attempt {
	last_event_id: Option<u64>,
	at: Instant,
}

/// A connector that answers each attempt with the next outcome of `plan`, and with
/// `Unavailable` once the plan is used up.
fn connector(
	plan: Vec<Result<ByteStream, ServiceError>>,
) -> (Arc<dyn EventConnector>, UnboundedReceiver<Attempt>) {
	let plan = Mutex::new(VecDeque::from(plan));
	let (attempts, received) = unbounded_channel();
	let mut mock = MockEventConnector::new();
	mock.expect_connect().returning(move |last_event_id| {
		let _ = attempts.send(Attempt {
			last_event_id,
			at: Instant::now(),
		});
		plan.lock()
			.unwrap()
			.pop_front()
			.unwrap_or(Err(ServiceError::Unavailable))
	});
	(Arc::new(mock), received)
}

fn sse(id: u64, event_type: &str, data: &str) -> String {
	format!("event: {event_type}\ndata: {data}\nid: {id}\n\n")
}

/// A connection that delivers `chunks` and ends.
fn ending(chunks: &[String]) -> ByteStream {
	let chunks: Vec<Result<Bytes, ServiceError>> = chunks
		.iter()
		.map(|chunk| Ok(Bytes::from(chunk.clone())))
		.collect();
	stream::iter(chunks).boxed()
}

/// A connection that delivers `chunks` and then stays open without a byte more.
fn lingering(chunks: &[String]) -> ByteStream {
	ending(chunks).chain(stream::pending()).boxed()
}

fn place_created(id: u64) -> FeedSignal {
	FeedSignal::Event(ServiceEvent {
		id,
		payload: EventPayload::PlaceCreated(serde_json::from_str(PLACE).unwrap()),
	})
}

fn follow(connector: Arc<dyn EventConnector>) -> (FeedSubscription, CancellationToken) {
	let shutdown = CancellationToken::new();
	let feed = EventFollower::spawn(connector, shutdown.clone());
	(feed.subscribe(), shutdown)
}

async fn next(subscription: &mut FeedSubscription) -> FeedSignal {
	tokio::time::timeout(DEADLINE, subscription.recv())
		.await
		.expect("a signal within the deadline")
		.expect("a running feed")
}

async fn next_attempt(attempts: &mut UnboundedReceiver<Attempt>) -> Attempt {
	tokio::time::timeout(DEADLINE, attempts.recv())
		.await
		.expect("an attempt within the deadline")
		.expect("a running follower")
}

/// True when the subscription holds no signal now.
async fn is_idle(subscription: &mut FeedSubscription) -> bool {
	tokio::time::timeout(Duration::ZERO, subscription.recv())
		.await
		.is_err()
}

#[tokio::test(start_paused = true)]
async fn delivers_typed_events_in_stream_order_once_connected() {
	let chunks = [sse(1, "place.created", PLACE), sse(2, "job.progress", JOB)];
	let (connector, _attempts) = connector(vec![Ok(lingering(&chunks))]);
	let (mut subscription, _shutdown) = follow(connector);
	assert_eq!(next(&mut subscription).await, FeedSignal::Connected);
	assert_eq!(next(&mut subscription).await, FeedSignal::Reset);
	assert_eq!(next(&mut subscription).await, place_created(1));
	let FeedSignal::Event(event) = next(&mut subscription).await else {
		panic!("expected an event");
	};
	assert_eq!(event.id, 2);
	let EventPayload::JobProgress(job) = event.payload else {
		panic!("expected job progress, got {:?}", event.payload);
	};
	assert_eq!((job.processed, job.total), (4, 10));
}

#[tokio::test(start_paused = true)]
async fn reconnects_with_the_id_of_the_last_event() {
	let (connector, mut attempts) = connector(vec![
		Ok(ending(&[sse(7, "place.created", PLACE)])),
		Ok(lingering(&[])),
	]);
	let (mut subscription, _shutdown) = follow(connector);
	assert_eq!(next(&mut subscription).await, FeedSignal::Connected);
	assert_eq!(next(&mut subscription).await, FeedSignal::Reset);
	assert_eq!(next(&mut subscription).await, place_created(7));
	assert_eq!(next(&mut subscription).await, FeedSignal::Disconnected);
	assert_eq!(next(&mut subscription).await, FeedSignal::Connected);
	assert_eq!(next_attempt(&mut attempts).await.last_event_id, None);
	assert_eq!(next_attempt(&mut attempts).await.last_event_id, Some(7));
	assert!(is_idle(&mut subscription).await);
}

#[tokio::test(start_paused = true)]
async fn waits_double_from_the_initial_backoff_up_to_the_cap() {
	let (connector, mut attempts) = connector(Vec::new());
	let (mut subscription, _shutdown) = follow(connector);
	let mut times = Vec::new();
	for _ in 0..10 {
		times.push(next_attempt(&mut attempts).await.at);
	}
	let waits: Vec<Duration> = times.windows(2).map(|pair| pair[1] - pair[0]).collect();
	let expected: Vec<Duration> = [500, 1000, 2000, 4000, 8000, 16000, 30000, 30000, 30000]
		.into_iter()
		.map(Duration::from_millis)
		.collect();
	assert_eq!(waits, expected);
	assert_eq!(waits[0], RECONNECT_BACKOFF_INITIAL);
	assert_eq!(waits[8], RECONNECT_BACKOFF_MAX);
	// Failed attempts are no connection: they signal nothing.
	assert!(is_idle(&mut subscription).await);
}

#[tokio::test(start_paused = true)]
async fn backoff_starts_again_after_a_connection_that_delivered_data() {
	let (connector, mut attempts) = connector(vec![
		Err(ServiceError::Unavailable),
		Err(ServiceError::Timeout),
		Ok(ending(&[HEARTBEAT.to_owned()])),
	]);
	let (_subscription, _shutdown) = follow(connector);
	let mut times = Vec::new();
	for _ in 0..5 {
		times.push(next_attempt(&mut attempts).await.at);
	}
	let waits: Vec<Duration> = times.windows(2).map(|pair| pair[1] - pair[0]).collect();
	let expected: Vec<Duration> = [500, 1000, 500, 1000]
		.into_iter()
		.map(Duration::from_millis)
		.collect();
	assert_eq!(waits, expected);
}

#[tokio::test(start_paused = true)]
async fn a_silent_connection_counts_as_lost_after_the_stall_timeout() {
	let (connector, mut attempts) = connector(vec![
		Ok(lingering(&[sse(3, "place.created", PLACE)])),
		Ok(lingering(&[])),
	]);
	let (mut subscription, _shutdown) = follow(connector);
	let start = next_attempt(&mut attempts).await.at;
	assert_eq!(next(&mut subscription).await, FeedSignal::Connected);
	assert_eq!(next(&mut subscription).await, FeedSignal::Reset);
	assert_eq!(next(&mut subscription).await, place_created(3));
	assert_eq!(next(&mut subscription).await, FeedSignal::Disconnected);
	assert_eq!(Instant::now() - start, STALL_TIMEOUT);
	let retry = next_attempt(&mut attempts).await;
	assert_eq!(retry.last_event_id, Some(3));
	assert_eq!(retry.at - start, STALL_TIMEOUT + RECONNECT_BACKOFF_INITIAL);
	assert_eq!(next(&mut subscription).await, FeedSignal::Connected);
}

#[tokio::test(start_paused = true)]
async fn heartbeats_every_fifteen_seconds_keep_the_connection() {
	let heartbeats = stream::unfold((), |()| async {
		tokio::time::sleep(Duration::from_secs(15)).await;
		Some((Ok(Bytes::from_static(HEARTBEAT.as_bytes())), ()))
	});
	let (connector, mut attempts) = connector(vec![Ok(heartbeats.boxed())]);
	let (mut subscription, _shutdown) = follow(connector);
	assert_eq!(next(&mut subscription).await, FeedSignal::Connected);
	assert_eq!(next(&mut subscription).await, FeedSignal::Reset);
	tokio::time::sleep(Duration::from_secs(600)).await;
	assert!(is_idle(&mut subscription).await);
	next_attempt(&mut attempts).await;
	assert!(attempts.try_recv().is_err(), "connected more than once");
}

#[tokio::test(start_paused = true)]
async fn a_reset_from_the_service_is_passed_on_and_resumed_from() {
	let (connector, mut attempts) = connector(vec![
		Ok(ending(&[sse(9, "reset", "{}")])),
		Ok(lingering(&[])),
	]);
	let (mut subscription, _shutdown) = follow(connector);
	assert_eq!(next(&mut subscription).await, FeedSignal::Connected);
	// The first connection's, then the service's.
	assert_eq!(next(&mut subscription).await, FeedSignal::Reset);
	assert_eq!(next(&mut subscription).await, FeedSignal::Reset);
	assert_eq!(next(&mut subscription).await, FeedSignal::Disconnected);
	assert_eq!(next(&mut subscription).await, FeedSignal::Connected);
	next_attempt(&mut attempts).await;
	assert_eq!(next_attempt(&mut attempts).await.last_event_id, Some(9));
}

#[tokio::test(start_paused = true)]
async fn the_first_connection_signals_connected_then_reset() {
	let (connector, _attempts) = connector(vec![Ok(lingering(&[]))]);
	let (mut subscription, _shutdown) = follow(connector);
	assert_eq!(next(&mut subscription).await, FeedSignal::Connected);
	assert_eq!(next(&mut subscription).await, FeedSignal::Reset);
	assert!(is_idle(&mut subscription).await);
}

#[tokio::test(start_paused = true)]
async fn a_reconnect_without_an_event_id_signals_reset() {
	let (connector, mut attempts) = connector(vec![
		Ok(ending(&[HEARTBEAT.to_owned()])),
		Ok(lingering(&[])),
	]);
	let (mut subscription, _shutdown) = follow(connector);
	assert_eq!(next(&mut subscription).await, FeedSignal::Connected);
	assert_eq!(next(&mut subscription).await, FeedSignal::Reset);
	assert_eq!(next(&mut subscription).await, FeedSignal::Disconnected);
	assert_eq!(next(&mut subscription).await, FeedSignal::Connected);
	assert_eq!(next(&mut subscription).await, FeedSignal::Reset);
	assert_eq!(next_attempt(&mut attempts).await.last_event_id, None);
	assert_eq!(next_attempt(&mut attempts).await.last_event_id, None);
}

#[tokio::test(start_paused = true)]
async fn undecodable_events_signal_reset_and_unknown_types_are_skipped() {
	let chunks = [
		sse(4, "place.renamed", "{}"),
		sse(5, "place.created", r#"{"name":1}"#),
		"event: place.created\ndata: {}\nid: five\n\n".to_owned(),
		sse(6, "place.created", PLACE),
	];
	let (connector, _attempts) = connector(vec![Ok(lingering(&chunks))]);
	let (mut subscription, _shutdown) = follow(connector);
	assert_eq!(next(&mut subscription).await, FeedSignal::Connected);
	assert_eq!(next(&mut subscription).await, FeedSignal::Reset);
	assert_eq!(next(&mut subscription).await, FeedSignal::Reset);
	assert_eq!(next(&mut subscription).await, FeedSignal::Reset);
	assert_eq!(next(&mut subscription).await, place_created(6));
}

#[tokio::test(start_paused = true)]
async fn a_lagging_subscriber_gets_reset_and_the_others_every_signal() {
	let (chunks, stream) = mpsc::unbounded::<Result<Bytes, ServiceError>>();
	let (connector, _attempts) = connector(vec![Ok(stream.boxed())]);
	let shutdown = CancellationToken::new();
	let feed = EventFollower::spawn(connector, shutdown.clone());
	let mut reader = feed.subscribe();
	let mut sleeper = feed.subscribe();
	assert_eq!(next(&mut reader).await, FeedSignal::Connected);
	assert_eq!(next(&mut reader).await, FeedSignal::Reset);
	let count = u64::try_from(BROADCAST_CAPACITY).unwrap() + 100;
	for id in 1..=count {
		let chunk = Bytes::from(sse(id, "place.created", PLACE));
		chunks.unbounded_send(Ok(chunk)).unwrap();
		assert_eq!(next(&mut reader).await, place_created(id));
	}
	assert_eq!(next(&mut sleeper).await, FeedSignal::Reset);
	let FeedSignal::Event(oldest_kept) = next(&mut sleeper).await else {
		panic!("expected an event after the reset");
	};
	assert!(oldest_kept.id > 1);
	shutdown.cancel();
}

#[tokio::test(start_paused = true)]
async fn several_subscribers_share_one_connection() {
	let (connector, mut attempts) =
		connector(vec![Ok(lingering(&[sse(1, "place.created", PLACE)]))]);
	let shutdown = CancellationToken::new();
	let feed = EventFollower::spawn(connector, shutdown.clone());
	let mut subscriptions = [feed.subscribe(), feed.subscribe(), feed.subscribe()];
	for subscription in &mut subscriptions {
		assert_eq!(next(subscription).await, FeedSignal::Connected);
		assert_eq!(next(subscription).await, FeedSignal::Reset);
		assert_eq!(next(subscription).await, place_created(1));
	}
	next_attempt(&mut attempts).await;
	assert!(attempts.try_recv().is_err(), "connected more than once");
}

#[tokio::test(start_paused = true)]
async fn shutdown_ends_the_subscriptions() {
	let (connector, _attempts) = connector(vec![Ok(lingering(&[]))]);
	let (mut subscription, shutdown) = follow(connector);
	assert_eq!(next(&mut subscription).await, FeedSignal::Connected);
	assert_eq!(next(&mut subscription).await, FeedSignal::Reset);
	shutdown.cancel();
	assert_eq!(next(&mut subscription).await, FeedSignal::Disconnected);
	let end = tokio::time::timeout(DEADLINE, subscription.recv())
		.await
		.expect("the end within the deadline");
	assert_eq!(end, None);
}
