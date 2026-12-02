//! The event feed: one follower of the service's event stream per process, and its subscribers.

use std::{
	pin::pin,
	sync::{
		Arc,
		atomic::{AtomicBool, Ordering},
	},
	time::Duration,
};

use async_trait::async_trait;
use bytes::Bytes;
use eventsource_stream::{Event, Eventsource};
use futures::{Stream, StreamExt, stream::BoxStream};
use tokio::sync::broadcast::{self, error::RecvError};
use tokio_util::sync::CancellationToken;

use crate::{
	error::ServiceError,
	events::{EventPayload, ServiceEvent},
};

/// The first wait before reconnecting; each failed attempt doubles it.
pub const RECONNECT_BACKOFF_INITIAL: Duration = Duration::from_millis(500);
/// The longest wait before reconnecting.
pub const RECONNECT_BACKOFF_MAX: Duration = Duration::from_secs(30);
/// How long a connection may deliver nothing, neither an event nor a heartbeat, before it counts
/// as lost. The service sends a heartbeat at least every 15 s.
pub const STALL_TIMEOUT: Duration = Duration::from_secs(45);
/// How many signals a subscriber may fall behind before it gets `Reset` instead.
pub const BROADCAST_CAPACITY: usize = 1024;

/// What the feed tells its subscribers.
#[derive(Debug, Clone, PartialEq)]
#[expect(
	clippy::large_enum_variant,
	reason = "a signal lives in the broadcast buffer at most; boxing would add an allocation per event"
)]
pub enum FeedSignal {
	/// An event of the service, in the order of the stream.
	Event(ServiceEvent),
	/// What the subscriber holds may be stale, and it refetches: the service sent `reset`, the
	/// follower could not resume after a lost connection, an event could not be decoded, or the
	/// subscriber fell behind the feed's buffer.
	Reset,
	/// The follower opened the stream.
	Connected,
	/// The follower lost the stream, and reconnects by itself.
	Disconnected,
}

/// The service's events for any number of subscribers, over one connection.
#[cfg_attr(feature = "mocks", mockall::automock)]
pub trait EventFeed: Send + Sync {
	/// A subscription to the signals from now on.
	fn subscribe(&self) -> FeedSubscription;
}

/// One subscriber's signals, in order.
#[derive(Debug)]
pub struct FeedSubscription {
	receiver: broadcast::Receiver<FeedSignal>,
}

impl FeedSubscription {
	/// Wraps a receiver of a feed's channel; a test can hand out receivers of its own channel.
	#[must_use]
	pub fn new(receiver: broadcast::Receiver<FeedSignal>) -> Self {
		Self { receiver }
	}

	/// The next signal, or `None` once the feed has stopped. A subscriber that fell behind the
	/// buffer gets one `Reset` in place of the signals it lost. Cancel-safe.
	pub async fn recv(&mut self) -> Option<FeedSignal> {
		match self.receiver.recv().await {
			Ok(signal) => Some(signal),
			Err(RecvError::Lagged(_)) => Some(FeedSignal::Reset),
			Err(RecvError::Closed) => None,
		}
	}
}

/// The service's event stream as it arrives: chunks of bytes, or the failure that ends it.
pub type ByteStream = BoxStream<'static, Result<Bytes, ServiceError>>;

/// Opens the service's event stream.
#[cfg_attr(feature = "mocks", mockall::automock)]
#[async_trait]
pub trait EventConnector: Send + Sync {
	/// Opens the stream; with `last_event_id`, the service resumes after that event.
	///
	/// # Errors
	/// When the stream cannot be opened; see [`ServiceError`].
	async fn connect(&self, last_event_id: Option<u64>) -> Result<ByteStream, ServiceError>;
}

/// The feed of the one follower of the service's event stream.
///
/// The follower is a background task. It opens the stream through its [`EventConnector`], hands
/// every event to the subscribers, and reconnects after a lost connection with the id of the last
/// event it received, waiting [`RECONNECT_BACKOFF_INITIAL`] and twice as long after each failed
/// attempt, up to [`RECONNECT_BACKOFF_MAX`]. A connection that delivers nothing for
/// [`STALL_TIMEOUT`] counts as lost.
#[derive(Debug)]
pub struct EventFollower {
	/// Never read: subscribing clones it, and only the task's sender keeps the channel open.
	template: broadcast::Receiver<FeedSignal>,
}

impl EventFollower {
	/// Starts the follower task on the current Tokio runtime; it runs until `shutdown` is
	/// cancelled, and its subscriptions end then.
	#[must_use]
	pub fn spawn(connector: Arc<dyn EventConnector>, shutdown: CancellationToken) -> Self {
		let (signals, template) = broadcast::channel(BROADCAST_CAPACITY);
		let task = FollowerTask {
			connector,
			signals,
			last_event_id: None,
			connected_before: false,
		};
		tokio::spawn(task.run(shutdown));
		Self { template }
	}
}

impl EventFeed for EventFollower {
	fn subscribe(&self) -> FeedSubscription {
		FeedSubscription::new(self.template.resubscribe())
	}
}

/// The follower's loop and its state between connections.
struct FollowerTask {
	connector: Arc<dyn EventConnector>,
	signals: broadcast::Sender<FeedSignal>,
	last_event_id: Option<u64>,
	connected_before: bool,
}

/// Why a connection ended before its stream did.
#[derive(Debug, thiserror::Error)]
enum Interruption {
	#[error(transparent)]
	Failed(ServiceError),
	#[error("nothing arrived within the stall timeout")]
	Stalled,
}

impl FollowerTask {
	async fn run(mut self, shutdown: CancellationToken) {
		let mut backoff = RECONNECT_BACKOFF_INITIAL;
		loop {
			let connected = tokio::select! {
				() = shutdown.cancelled() => return,
				connected = self.connector.connect(self.last_event_id) => connected,
			};
			match connected {
				Ok(chunks) => {
					if self.follow(chunks, &shutdown).await {
						backoff = RECONNECT_BACKOFF_INITIAL;
					}
				}
				Err(error) => tracing::debug!(%error, "cannot open the event stream"),
			}
			tokio::select! {
				() = shutdown.cancelled() => return,
				() = tokio::time::sleep(backoff) => {}
			}
			backoff = (backoff * 2).min(RECONNECT_BACKOFF_MAX);
		}
	}

	/// Follows one connection until it ends, fails, stalls or shutdown; returns whether it
	/// delivered any data.
	async fn follow(&mut self, chunks: ByteStream, shutdown: &CancellationToken) -> bool {
		tracing::info!(last_event_id = ?self.last_event_id, "following the event stream");
		self.send(FeedSignal::Connected);
		// Without an id the service starts with live events, so whatever happened during the
		// drop is lost.
		if self.connected_before && self.last_event_id.is_none() {
			self.send(FeedSignal::Reset);
		}
		self.connected_before = true;
		let delivered = AtomicBool::new(false);
		{
			// The parser does not surface comments, so data is noticed on the raw chunks.
			let mut events = pin!(
				stall_guarded(chunks)
					.inspect(|chunk| {
						if chunk.is_ok() {
							delivered.store(true, Ordering::Relaxed);
						}
					})
					.eventsource()
			);
			loop {
				let next = tokio::select! {
					() = shutdown.cancelled() => break,
					next = events.next() => next,
				};
				match next {
					Some(Ok(event)) => self.dispatch(&event),
					Some(Err(error)) => {
						tracing::info!(%error, "lost the event stream");
						break;
					}
					None => {
						tracing::info!("the event stream ended");
						break;
					}
				}
			}
		}
		self.send(FeedSignal::Disconnected);
		delivered.load(Ordering::Relaxed)
	}

	fn dispatch(&mut self, event: &Event) {
		let Ok(id) = event.id.parse::<u64>() else {
			tracing::warn!(id = %event.id, "event without a numeric id");
			self.send(FeedSignal::Reset);
			return;
		};
		self.last_event_id = Some(id);
		match decode(id, &event.event, &event.data) {
			Ok(Some(signal)) => self.send(signal),
			Ok(None) => {
				tracing::debug!(id, r#type = %event.event, "skipped an event of an unknown type");
			}
			Err(error) => {
				tracing::warn!(id, r#type = %event.event, %error, "undecodable event");
				self.send(FeedSignal::Reset);
			}
		}
	}

	fn send(&self, signal: FeedSignal) {
		// Fails only when nobody can subscribe any more; there is no one to tell.
		let _ = self.signals.send(signal);
	}
}

/// Ends `chunks` with [`Interruption::Stalled`] when no chunk arrives for [`STALL_TIMEOUT`].
fn stall_guarded(chunks: ByteStream) -> impl Stream<Item = Result<Bytes, Interruption>> {
	futures::stream::unfold(Some(chunks), |chunks| async move {
		let mut chunks = chunks?;
		match tokio::time::timeout(STALL_TIMEOUT, chunks.next()).await {
			Ok(Some(chunk)) => Some((chunk.map_err(Interruption::Failed), Some(chunks))),
			Ok(None) => None,
			Err(_) => Some((Err(Interruption::Stalled), None)),
		}
	})
}

/// The signal for an event of the stream; `None` for a type this client does not know.
fn decode(id: u64, event_type: &str, data: &str) -> Result<Option<FeedSignal>, serde_json::Error> {
	let payload = match event_type {
		"place.created" => EventPayload::PlaceCreated(serde_json::from_str(data)?),
		"place.updated" => EventPayload::PlaceUpdated(serde_json::from_str(data)?),
		"place.deleted" => EventPayload::PlaceDeleted(serde_json::from_str(data)?),
		"job.progress" => EventPayload::JobProgress(serde_json::from_str(data)?),
		"job.completed" => EventPayload::JobCompleted(serde_json::from_str(data)?),
		"job.failed" => EventPayload::JobFailed(serde_json::from_str(data)?),
		"job.cancelled" => EventPayload::JobCancelled(serde_json::from_str(data)?),
		"reset" => return Ok(Some(FeedSignal::Reset)),
		_ => return Ok(None),
	};
	Ok(Some(FeedSignal::Event(ServiceEvent { id, payload })))
}
