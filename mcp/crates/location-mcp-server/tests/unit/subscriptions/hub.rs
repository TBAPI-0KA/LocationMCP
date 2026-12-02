//! The in-memory hub against mocked targets: who receives what, who is dropped, what a late
//! stream is sent, and how each recipient's outbox sends.

use std::{future::pending, sync::Arc};

use futures::future::BoxFuture;
use location_mcp_server::{
	legacy::{
		SessionState,
		logging::{FEED_CONNECTED, FEED_DISCONNECTED, MockLogSink},
	},
	subscriptions::{
		Listening, MockNotificationTarget, NotificationTarget, SubscriptionHub, Undelivered,
		hub::{DELIVERY_TIMEOUT, InMemorySubscriptionHub, REPLAY_CAPACITY},
	},
};
use mockall::Sequence;
use rmcp::model::SubscriptionFilter;
use tokio::{
	sync::mpsc::{self, UnboundedReceiver, UnboundedSender},
	time::Instant,
};
use tokio_util::sync::CancellationToken;

use super::{JOB_URI, PLACE_URI, RESULT_URI};
use crate::legacy::text;

type Delivery = BoxFuture<'static, Result<(), Undelivered>>;

fn delivered() -> Delivery {
	Box::pin(async { Ok(()) })
}

fn failed() -> Delivery {
	Box::pin(async { Err(Undelivered) })
}

fn stalled() -> Delivery {
	Box::pin(pending())
}

/// A send that succeeds once `release` is cancelled.
fn held(release: &CancellationToken) -> Delivery {
	let release = release.clone();
	Box::pin(async move {
		release.cancelled().await;
		Ok(())
	})
}

/// What a target was sent, as its sends tell it.
#[derive(Debug, PartialEq, Eq)]
enum Sent {
	ListChanged,
	Updated(String),
}

fn updated(uri: &str) -> Sent {
	Sent::Updated(uri.to_owned())
}

/// A send that tells `what` as it starts, then goes on as `then`.
fn told<T: Send + 'static>(tell: &UnboundedSender<T>, what: T, then: Delivery) -> Delivery {
	let tell = tell.clone();
	Box::pin(async move {
		let _ = tell.send(what);
		then.await
	})
}

/// A target that takes every notification: each send tells what it sends as it starts, then goes
/// on as `then` makes it. The channel closes once nothing can send to the target any more.
fn recording(
	then: impl Fn() -> Delivery + Clone + Send + 'static,
) -> (Arc<dyn NotificationTarget>, UnboundedReceiver<Sent>) {
	let (tell, sent) = mpsc::unbounded_channel();
	let mut target = MockNotificationTarget::new();
	let (listed, list_then) = (tell.clone(), then.clone());
	target
		.expect_resource_list_changed()
		.returning(move || told(&listed, Sent::ListChanged, list_then()));
	target
		.expect_resource_updated()
		.returning(move |uri| told(&tell, updated(uri), then()));
	(Arc::new(target), sent)
}

/// The state of a session whose log must take nothing: the sink has no expectations.
fn state() -> SessionState {
	SessionState::new(Arc::new(MockLogSink::new()))
}

/// The state of a session whose log takes every message, and the texts its sends tell as they
/// start.
fn logged() -> (SessionState, UnboundedReceiver<String>) {
	let (tell, texts) = mpsc::unbounded_channel();
	let mut sink = MockLogSink::new();
	sink.expect_send()
		.returning(move |message| told(&tell, text(&message), delivered()));
	(SessionState::new(Arc::new(sink)), texts)
}

/// Fails the test instead of hanging it; longer than any send may take.
async fn within<T>(what: &str, future: impl Future<Output = T>) -> T {
	tokio::time::timeout(2 * DELIVERY_TIMEOUT, future)
		.await
		.unwrap_or_else(|_| panic!("timed out: {what}"))
}

/// The next send a recording target or log tells.
async fn next<T>(sent: &mut UnboundedReceiver<T>) -> T {
	within("a send", sent.recv())
		.await
		.expect("a target that can still be sent to")
}

/// A target that takes `list_changes` list changes, and no updates.
fn list_changes(times: usize) -> Arc<dyn NotificationTarget> {
	let mut target = MockNotificationTarget::new();
	target
		.expect_resource_list_changed()
		.times(times)
		.returning(delivered);
	Arc::new(target)
}

/// A target that takes one update of `uri`, and nothing else.
fn one_update(uri: &'static str) -> Arc<dyn NotificationTarget> {
	let mut target = MockNotificationTarget::new();
	target
		.expect_resource_updated()
		.withf(move |updated| updated == uri)
		.times(1)
		.returning(|_| delivered());
	Arc::new(target)
}

/// A target that must receive nothing: the mock has no expectations.
fn silent() -> Arc<dyn NotificationTarget> {
	Arc::new(MockNotificationTarget::new())
}

fn list_changed_filter() -> SubscriptionFilter {
	SubscriptionFilter::builder()
		.resources_list_changed()
		.build()
}

fn uris_filter(uris: &[&str]) -> SubscriptionFilter {
	SubscriptionFilter::builder()
		.resource_subscriptions(uris.iter().copied())
		.build()
}

fn everything_filter() -> SubscriptionFilter {
	SubscriptionFilter::builder()
		.resources_list_changed()
		.resource_subscriptions([PLACE_URI, JOB_URI, RESULT_URI])
		.build()
}

/// Registers a stream at the hub's position, so that nothing sent before is replayed to it.
fn listen(
	hub: &InMemorySubscriptionHub,
	target: Arc<dyn NotificationTarget>,
	filter: &SubscriptionFilter,
) -> Listening {
	hub.add_listener(target, filter, hub.position())
}

#[tokio::test]
async fn list_changes_reach_every_session_and_the_streams_that_accepted_them() {
	let hub = InMemorySubscriptionHub::default();
	listen(&hub, list_changes(1), &list_changed_filter());
	listen(&hub, silent(), &uris_filter(&[PLACE_URI]));
	hub.open_session(list_changes(1), state());
	hub.list_changed();
}

#[tokio::test]
async fn updates_reach_only_the_streams_and_sessions_that_follow_the_uri() {
	let hub = InMemorySubscriptionHub::default();
	listen(
		&hub,
		one_update(PLACE_URI),
		&uris_filter(&[PLACE_URI, JOB_URI]),
	);
	listen(&hub, silent(), &uris_filter(&[JOB_URI]));
	listen(&hub, silent(), &list_changed_filter());
	let follower = hub.open_session(one_update(PLACE_URI), state());
	hub.subscribe(follower, PLACE_URI);
	let other = hub.open_session(silent(), state());
	hub.subscribe(other, RESULT_URI);
	hub.open_session(silent(), state());
	hub.updated(PLACE_URI);
}

#[tokio::test]
async fn nothing_reaches_an_unsubscribed_uri_a_closed_session_or_a_removed_stream() {
	let hub = InMemorySubscriptionHub::default();
	let unsubscribed = hub.open_session(list_changes(1), state());
	hub.subscribe(unsubscribed, PLACE_URI);
	hub.unsubscribe(unsubscribed, PLACE_URI);
	let closed = hub.open_session(silent(), state());
	hub.subscribe(closed, PLACE_URI);
	hub.close_session(closed);
	let removed = listen(&hub, silent(), &uris_filter(&[PLACE_URI]));
	hub.remove_listener(removed.id);
	hub.updated(PLACE_URI);
	hub.list_changed();
	assert_eq!(hub.subscribed_uris(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_failed_delivery_drops_that_stream_and_spares_the_others() {
	let hub = InMemorySubscriptionHub::default();
	let mut failing = MockNotificationTarget::new();
	failing
		.expect_resource_list_changed()
		.times(1)
		.returning(failed);
	let dropped = listen(&hub, Arc::new(failing), &list_changed_filter());
	let (target, mut sent) = recording(delivered);
	let kept = listen(&hub, target, &list_changed_filter());
	hub.list_changed();
	within(
		"the failed stream is told to end",
		dropped.evicted.cancelled(),
	)
	.await;
	assert_eq!(next(&mut sent).await, Sent::ListChanged);
	assert!(!kept.evicted.is_cancelled());
	// The failing stream takes one call: the next goes to the other alone.
	hub.list_changed();
	assert_eq!(next(&mut sent).await, Sent::ListChanged);
}

#[tokio::test(start_paused = true)]
async fn a_delivery_that_stalls_drops_the_stream_after_the_timeout() {
	let hub = InMemorySubscriptionHub::default();
	let mut stalling = MockNotificationTarget::new();
	stalling
		.expect_resource_updated()
		.times(1)
		.returning(|_| stalled());
	let stalled = listen(
		&hub,
		Arc::new(stalling),
		&uris_filter(&[PLACE_URI, JOB_URI]),
	);
	let other = listen(&hub, one_update(PLACE_URI), &uris_filter(&[PLACE_URI]));
	let session = hub.open_session(one_update(PLACE_URI), state());
	hub.subscribe(session, PLACE_URI);
	let started = Instant::now();
	hub.updated(PLACE_URI);
	within(
		"the stalled stream is told to end",
		stalled.evicted.cancelled(),
	)
	.await;
	assert_eq!(started.elapsed(), DELIVERY_TIMEOUT);
	assert!(!other.evicted.is_cancelled());
	// Only the stalled listener followed the job.
	assert_eq!(hub.subscribed_uris(), [PLACE_URI]);
}

#[tokio::test(start_paused = true)]
async fn a_recipient_whose_send_stalls_delays_no_other() {
	let hub = InMemorySubscriptionHub::default();
	let (stalling, mut stalled_sent) = recording(stalled);
	let stalled = listen(&hub, stalling, &everything_filter());
	let (target, mut sent) = recording(delivered);
	let session = hub.open_session(target, state());
	hub.subscribe(session, PLACE_URI);
	let started = Instant::now();
	hub.updated(PLACE_URI);
	hub.list_changed();
	assert_eq!(next(&mut stalled_sent).await, updated(PLACE_URI));
	assert_eq!(next(&mut sent).await, updated(PLACE_URI));
	assert_eq!(next(&mut sent).await, Sent::ListChanged);
	assert!(started.elapsed() < DELIVERY_TIMEOUT);
	assert!(!stalled.evicted.is_cancelled(), "still within its send");
}

#[tokio::test(start_paused = true)]
async fn a_notification_still_pending_is_sent_once() {
	let hub = InMemorySubscriptionHub::default();
	let release = CancellationToken::new();
	let holding = release.clone();
	let (target, mut sent) = recording(move || held(&holding));
	listen(&hub, target, &everything_filter());
	hub.updated(RESULT_URI);
	// That first send holds the outbox while the next notifications arrive.
	assert_eq!(next(&mut sent).await, updated(RESULT_URI));
	hub.updated(PLACE_URI);
	hub.updated(JOB_URI);
	hub.updated(PLACE_URI);
	hub.list_changed();
	hub.list_changed();
	release.cancel();
	assert_eq!(next(&mut sent).await, updated(PLACE_URI));
	assert_eq!(next(&mut sent).await, updated(JOB_URI));
	assert_eq!(next(&mut sent).await, Sent::ListChanged);
	// Nothing else was pending: the next notification is the next send.
	hub.updated(RESULT_URI);
	assert_eq!(next(&mut sent).await, updated(RESULT_URI));
}

#[tokio::test(start_paused = true)]
async fn a_change_during_its_send_is_sent_again() {
	let hub = InMemorySubscriptionHub::default();
	let release = CancellationToken::new();
	let holding = release.clone();
	let (target, mut sent) = recording(move || held(&holding));
	let session = hub.open_session(target, state());
	hub.subscribe(session, PLACE_URI);
	hub.updated(PLACE_URI);
	assert_eq!(next(&mut sent).await, updated(PLACE_URI));
	hub.updated(PLACE_URI);
	release.cancel();
	assert_eq!(next(&mut sent).await, updated(PLACE_URI));
}

#[tokio::test(start_paused = true)]
async fn a_session_that_missed_a_notification_gets_the_next_and_can_still_subscribe() {
	let hub = InMemorySubscriptionHub::default();
	let (tell, mut sent) = mpsc::unbounded_channel();
	let mut sequence = Sequence::new();
	let mut target = MockNotificationTarget::new();
	let failing = tell.clone();
	target
		.expect_resource_list_changed()
		.times(1)
		.in_sequence(&mut sequence)
		.returning(move || told(&failing, Sent::ListChanged, failed()));
	let listed = tell.clone();
	target
		.expect_resource_list_changed()
		.times(1)
		.in_sequence(&mut sequence)
		.returning(move || told(&listed, Sent::ListChanged, delivered()));
	target
		.expect_resource_updated()
		.withf(|uri| uri == PLACE_URI)
		.times(1)
		.in_sequence(&mut sequence)
		.returning(move |uri| told(&tell, updated(uri), delivered()));
	let session = hub.open_session(Arc::new(target), state());
	hub.list_changed();
	assert_eq!(next(&mut sent).await, Sent::ListChanged);
	hub.list_changed();
	assert_eq!(next(&mut sent).await, Sent::ListChanged);
	hub.subscribe(session, PLACE_URI);
	assert_eq!(hub.subscribed_uris(), [PLACE_URI]);
	hub.updated(PLACE_URI);
	assert_eq!(next(&mut sent).await, updated(PLACE_URI));
}

#[tokio::test(start_paused = true)]
async fn a_session_whose_delivery_stalls_misses_that_notification_only() {
	let hub = InMemorySubscriptionHub::default();
	let (tell, mut sent) = mpsc::unbounded_channel();
	let mut sequence = Sequence::new();
	let mut target = MockNotificationTarget::new();
	let stalling = tell.clone();
	target
		.expect_resource_updated()
		.times(1)
		.in_sequence(&mut sequence)
		.returning(move |uri| told(&stalling, updated(uri), stalled()));
	target
		.expect_resource_updated()
		.withf(|uri| uri == PLACE_URI)
		.times(1)
		.in_sequence(&mut sequence)
		.returning(move |uri| told(&tell, updated(uri), delivered()));
	let session = hub.open_session(Arc::new(target), state());
	hub.subscribe(session, PLACE_URI);
	let started = Instant::now();
	hub.updated(PLACE_URI);
	assert_eq!(next(&mut sent).await, updated(PLACE_URI));
	// Taken while the first one stalls, the second follows it.
	hub.updated(PLACE_URI);
	assert_eq!(next(&mut sent).await, updated(PLACE_URI));
	assert_eq!(started.elapsed(), DELIVERY_TIMEOUT);
	assert_eq!(hub.subscribed_uris(), [PLACE_URI]);
}

#[tokio::test(start_paused = true)]
async fn a_removed_stream_and_a_closed_session_stop_sending_and_release_their_targets() {
	let hub = InMemorySubscriptionHub::default();
	let (stream_target, mut stream_sent) = recording(stalled);
	let (session_target, mut session_sent) = recording(stalled);
	let targets = [
		Arc::downgrade(&stream_target),
		Arc::downgrade(&session_target),
	];
	let stream = listen(&hub, stream_target, &everything_filter());
	let session = hub.open_session(session_target, state());
	hub.subscribe(session, PLACE_URI);
	let started = Instant::now();
	hub.updated(PLACE_URI);
	hub.list_changed();
	assert_eq!(next(&mut stream_sent).await, updated(PLACE_URI));
	assert_eq!(next(&mut session_sent).await, updated(PLACE_URI));
	hub.remove_listener(stream.id);
	hub.close_session(session);
	assert!(targets.iter().all(|target| target.upgrade().is_none()));
	// The stalled sends end at once, and the list changes queued behind them are never sent.
	for sent in [&mut stream_sent, &mut session_sent] {
		assert_eq!(within("the task stops", sent.recv()).await, None);
	}
	assert!(started.elapsed() < DELIVERY_TIMEOUT);
	assert!(
		!stream.evicted.is_cancelled(),
		"a removed stream is not evicted"
	);
}

#[tokio::test]
async fn a_sessions_state_is_kept_until_the_session_closes() {
	let hub = InMemorySubscriptionHub::default();
	let session = hub.open_session(silent(), state());
	assert!(hub.session_state(session).is_some());
	hub.close_session(session);
	assert!(hub.session_state(session).is_none());
}

#[tokio::test(start_paused = true)]
async fn the_feed_is_told_to_every_session_and_to_no_stream() {
	let hub = InMemorySubscriptionHub::default();
	listen(&hub, silent(), &list_changed_filter());
	let (first, mut first_log) = logged();
	let (second, mut second_log) = logged();
	hub.open_session(silent(), first);
	hub.open_session(silent(), second);
	for (connected, warning) in [(false, FEED_DISCONNECTED), (true, FEED_CONNECTED)] {
		hub.feed_changed(connected);
		for log in [&mut first_log, &mut second_log] {
			assert_eq!(next(log).await, warning);
		}
	}
}

#[tokio::test(start_paused = true)]
async fn a_session_whose_log_fails_misses_that_message_only() {
	let hub = InMemorySubscriptionHub::default();
	let (tell, mut failing_log) = mpsc::unbounded_channel();
	let mut sequence = Sequence::new();
	let mut sink = MockLogSink::new();
	let failed_tell = tell.clone();
	sink.expect_send()
		.times(1)
		.in_sequence(&mut sequence)
		.returning(move |message| told(&failed_tell, text(&message), failed()));
	sink.expect_send()
		.times(1)
		.in_sequence(&mut sequence)
		.returning(move |message| told(&tell, text(&message), delivered()));
	let failing = hub.open_session(silent(), SessionState::new(Arc::new(sink)));
	let (kept, mut kept_log) = logged();
	let kept = hub.open_session(silent(), kept);
	hub.feed_changed(false);
	assert_eq!(next(&mut failing_log).await, FEED_DISCONNECTED);
	assert_eq!(next(&mut kept_log).await, FEED_DISCONNECTED);
	hub.feed_changed(true);
	assert_eq!(next(&mut failing_log).await, FEED_CONNECTED);
	assert_eq!(next(&mut kept_log).await, FEED_CONNECTED);
	assert!(hub.session_state(failing).is_some());
	assert!(hub.session_state(kept).is_some());
}

#[tokio::test(start_paused = true)]
async fn a_feed_warning_still_waiting_takes_the_latest_state() {
	let hub = InMemorySubscriptionHub::default();
	let release = CancellationToken::new();
	let holding = release.clone();
	let (target, mut sent) = recording(move || held(&holding));
	let (state, mut log) = logged();
	hub.open_session(target, state);
	hub.list_changed();
	// That list change holds the session's outbox while the feed disconnects and connects again.
	assert_eq!(next(&mut sent).await, Sent::ListChanged);
	hub.feed_changed(false);
	hub.feed_changed(true);
	release.cancel();
	assert_eq!(next(&mut log).await, FEED_CONNECTED);
	// Nothing else was pending: the next notification is the next send, and no warning came first.
	hub.list_changed();
	assert_eq!(next(&mut sent).await, Sent::ListChanged);
	assert!(log.is_empty());
}

#[tokio::test]
async fn the_followed_uris_are_listed_once_each() {
	let hub = InMemorySubscriptionHub::default();
	listen(&hub, silent(), &uris_filter(&[PLACE_URI, JOB_URI]));
	let session = hub.open_session(silent(), state());
	hub.subscribe(session, PLACE_URI);
	hub.subscribe(session, RESULT_URI);
	assert_eq!(hub.subscribed_uris(), [JOB_URI, RESULT_URI, PLACE_URI]);
}

#[tokio::test(start_paused = true)]
async fn a_late_stream_is_sent_what_it_accepts_of_what_it_missed_once_each() {
	let hub = InMemorySubscriptionHub::default();
	let since = hub.position();
	hub.updated(PLACE_URI);
	hub.list_changed();
	hub.updated(JOB_URI);
	hub.updated(PLACE_URI);
	hub.list_changed();
	let (target, mut sent) = recording(delivered);
	let filter = SubscriptionFilter::builder()
		.resources_list_changed()
		.resource_subscription(PLACE_URI)
		.build();
	hub.add_listener(target, &filter, since);
	assert_eq!(next(&mut sent).await, Sent::ListChanged);
	assert_eq!(next(&mut sent).await, updated(PLACE_URI));
	// Registered, it receives what comes next, and nothing more of what it missed.
	hub.updated(PLACE_URI);
	assert_eq!(next(&mut sent).await, updated(PLACE_URI));
}

#[tokio::test]
async fn a_stream_registered_at_the_hubs_position_is_sent_nothing_from_before() {
	let hub = InMemorySubscriptionHub::default();
	hub.updated(PLACE_URI);
	hub.list_changed();
	let filter = SubscriptionFilter::builder()
		.resources_list_changed()
		.resource_subscription(PLACE_URI)
		.build();
	listen(&hub, silent(), &filter);
}

#[tokio::test]
async fn a_stream_accepted_before_the_kept_notifications_is_sent_all_it_accepts() {
	let hub = InMemorySubscriptionHub::default();
	let since = hub.position();
	for _ in 0..=REPLAY_CAPACITY {
		hub.updated(JOB_URI);
	}
	// Neither the list nor the place changed, but the hub no longer knows.
	let mut target = MockNotificationTarget::new();
	target
		.expect_resource_list_changed()
		.times(1)
		.returning(delivered);
	target
		.expect_resource_updated()
		.withf(|uri| uri == PLACE_URI)
		.times(1)
		.returning(|_| delivered());
	let filter = SubscriptionFilter::builder()
		.resources_list_changed()
		.resource_subscription(PLACE_URI)
		.build();
	hub.add_listener(Arc::new(target), &filter, since);
}

#[tokio::test(start_paused = true)]
async fn a_late_stream_that_fails_its_replay_is_dropped() {
	let hub = InMemorySubscriptionHub::default();
	let since = hub.position();
	hub.list_changed();
	hub.updated(PLACE_URI);
	let (tell, mut sent) = mpsc::unbounded_channel();
	let mut target = MockNotificationTarget::new();
	let failing = tell.clone();
	target
		.expect_resource_list_changed()
		.times(1)
		.returning(move || told(&failing, Sent::ListChanged, failed()));
	target
		.expect_resource_updated()
		.times(1)
		.returning(move |uri| told(&tell, updated(uri), delivered()));
	let filter = SubscriptionFilter::builder()
		.resources_list_changed()
		.resource_subscription(PLACE_URI)
		.build();
	let listening = hub.add_listener(Arc::new(target), &filter, since);
	within("the stream is told to end", listening.evicted.cancelled()).await;
	assert_eq!(hub.subscribed_uris(), Vec::<String>::new());
	// The failed list change ends the replay: the update queued behind it is never sent.
	assert_eq!(next(&mut sent).await, Sent::ListChanged);
	assert_eq!(within("the replay ends", sent.recv()).await, None);
}
