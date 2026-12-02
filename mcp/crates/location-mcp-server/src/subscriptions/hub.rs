//! The in-memory subscription hub.

use std::{
	collections::{BTreeSet, HashMap, HashSet, VecDeque},
	sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
	time::Duration,
};

use futures::future::BoxFuture;
use rmcp::model::SubscriptionFilter;
use tokio::sync::Notify;
use tokio_util::sync::{CancellationToken, DropGuard};

use super::{ListenerId, Listening, NotificationTarget, SessionId, SubscriptionHub, Undelivered};
use crate::legacy::SessionState;

/// How long one notification may take to reach its recipient. A listen stream that does not take
/// it in time is dropped like one whose send failed; a legacy session misses that notification
/// only, and its outbox moves on to the next.
pub const DELIVERY_TIMEOUT: Duration = Duration::from_secs(5);

/// How many of its latest notifications the hub keeps for the listen streams that register after
/// their acknowledgement. A stream accepted before the oldest one kept is sent a list change, if it
/// accepts one, and an update of every URI it follows instead.
pub const REPLAY_CAPACITY: usize = 64;

/// [`SubscriptionHub`] in memory, for one process. Every recipient, listen stream or legacy
/// session, has an outbox of its own: the notifications pending for it, oldest first, which a task
/// of its own sends one at a time, each bounded by [`DELIVERY_TIMEOUT`]. A notification still
/// pending for a recipient is not added again, so an outbox holds at most one list change and one
/// update per URI, and for a session one feed warning, which holds the feed's latest state. The hub
/// only fills the outboxes and never waits for a client, so a client slow to take its notifications
/// delays no other. A listen stream whose send fails or times out is dropped; a legacy session
/// misses that notification and stays until it closes.
#[derive(Default)]
pub struct InMemorySubscriptionHub {
	/// Shared with the tasks of the outboxes, which hold it weakly.
	state: Arc<Mutex<HubState>>,
}

#[derive(Default)]
struct HubState {
	next_id: u64,
	listeners: HashMap<ListenerId, ListenStream>,
	sessions: HashMap<SessionId, LegacySession>,
	/// The hub's position: how many notifications it has sent.
	sent: u64,
	/// The latest notifications, at most [`REPLAY_CAPACITY`], with their positions, oldest first.
	recent: VecDeque<(u64, Sent)>,
}

/// The listen stream of a 2026-07-28 client: what it accepted, fixed when it was acknowledged.
struct ListenStream {
	target: Arc<dyn NotificationTarget>,
	list_changed: bool,
	uris: HashSet<String>,
	evicted: CancellationToken,
	outbox: Outbox,
}

/// The session of a client of an earlier revision: where its notifications go, the URIs it
/// subscribed to, and what it keeps for the deprecated features. Sessions always receive list
/// changes.
struct LegacySession {
	target: Arc<dyn NotificationTarget>,
	uris: HashSet<String>,
	state: SessionState,
	outbox: Outbox,
}

#[derive(Clone, Copy)]
enum Recipient {
	Listener(ListenerId),
	Session(SessionId),
}

/// A notification as the hub keeps it for the streams that register late.
enum Sent {
	ListChanged,
	Updated(String),
}

/// What a pending send notifies, which tells it from the others in an outbox.
#[derive(PartialEq, Eq)]
enum Key {
	ListChanged,
	Updated(String),
	/// The warning to a session's log that the event feed disconnected or connected.
	FeedChanged,
}

/// One send of a notification or a log message to a recipient, made when its outbox's task gets
/// to it.
type Delivery = BoxFuture<'static, Result<(), Undelivered>>;

/// A recipient's outbox: its pending sends, oldest first and at most one per key, and the task
/// that makes them. The task stops when the outbox is dropped with its recipient's entry.
struct Outbox {
	pending: VecDeque<(Key, Delivery)>,
	wake: Arc<Notify>,
	_task: DropGuard,
}

impl Outbox {
	/// An empty outbox, whose task sends to `recipient` of `hub`.
	fn open(hub: Weak<Mutex<HubState>>, recipient: Recipient) -> Self {
		let wake = Arc::new(Notify::new());
		let task = CancellationToken::new();
		let sending = send_pending(hub, recipient, Arc::clone(&wake));
		tokio::spawn(task.clone().run_until_cancelled_owned(sending));
		Self {
			pending: VecDeque::new(),
			wake,
			_task: task.drop_guard(),
		}
	}

	/// Queues the send that `send` makes for `key`, unless one for `key` is pending already; a
	/// pending feed warning takes the newer state instead, and keeps its turn.
	fn push(&mut self, key: Key, send: impl FnOnce() -> Delivery) {
		match self.pending.iter_mut().find(|(pending, _)| *pending == key) {
			Some((Key::FeedChanged, pending)) => *pending = send(),
			Some(_) => {}
			None => {
				self.pending.push_back((key, send()));
				self.wake.notify_one();
			}
		}
	}
}

/// The task of `recipient`'s outbox: makes its sends, oldest first and one at a time, each bounded
/// by [`DELIVERY_TIMEOUT`], and waits while there is none. A send leaves the outbox before it is
/// made, so a change during the send queues a new one.
async fn send_pending(hub: Weak<Mutex<HubState>>, recipient: Recipient, wake: Arc<Notify>) {
	loop {
		let next = hub.upgrade().and_then(|hub| {
			let mut state = lock(&hub);
			state.outbox(recipient)?.pending.pop_front()
		});
		let Some((_, delivery)) = next else {
			wake.notified().await;
			continue;
		};
		let delivered = matches!(
			tokio::time::timeout(DELIVERY_TIMEOUT, delivery).await,
			Ok(Ok(()))
		);
		if !delivered && let Some(hub) = hub.upgrade() {
			lock(&hub).undelivered(recipient);
		}
	}
}

fn lock(state: &Mutex<HubState>) -> MutexGuard<'_, HubState> {
	state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl InMemorySubscriptionHub {
	fn state(&self) -> MutexGuard<'_, HubState> {
		lock(&self.state)
	}

	/// An empty outbox for `recipient`, with its task.
	fn outbox(&self, recipient: Recipient) -> Outbox {
		Outbox::open(Arc::downgrade(&self.state), recipient)
	}
}

impl HubState {
	fn next_id(&mut self) -> u64 {
		self.next_id += 1;
		self.next_id
	}

	/// Moves the position on by one notification, and keeps it for the streams that register late.
	fn record(&mut self, sent: Sent) {
		self.sent += 1;
		if self.recent.len() == REPLAY_CAPACITY {
			self.recent.pop_front();
		}
		self.recent.push_back((self.sent, sent));
	}

	/// What `stream`, accepted at the position `since`, missed of what the hub sent after it:
	/// whether the list changed, and the URIs it follows that were updated, each once. When the
	/// oldest notification kept is later than that, the stream may have missed anything it accepts.
	fn missed(&self, stream: &ListenStream, since: u64) -> (bool, BTreeSet<String>) {
		let kept = self
			.recent
			.front()
			.is_none_or(|(first, _)| *first <= since + 1);
		if !kept {
			return (stream.list_changed, stream.uris.iter().cloned().collect());
		}
		let mut list_changed = false;
		let mut uris = BTreeSet::new();
		for (_, sent) in self.recent.iter().filter(|(position, _)| *position > since) {
			match sent {
				Sent::ListChanged => list_changed |= stream.list_changed,
				Sent::Updated(uri) => {
					if stream.uris.contains(uri) {
						uris.insert(uri.clone());
					}
				}
			}
		}
		(list_changed, uris)
	}

	/// The outbox of `recipient`; `None` once it left the hub.
	fn outbox(&mut self, recipient: Recipient) -> Option<&mut Outbox> {
		match recipient {
			Recipient::Listener(id) => self.listeners.get_mut(&id).map(|stream| &mut stream.outbox),
			Recipient::Session(id) => self
				.sessions
				.get_mut(&id)
				.map(|session| &mut session.outbox),
		}
	}

	/// After a send to `recipient` failed or timed out: drops a listen stream, which stops its
	/// task, and tells it to end; a session stays until it closes and misses that send only.
	fn undelivered(&mut self, recipient: Recipient) {
		match recipient {
			Recipient::Listener(id) => {
				if let Some(listener) = self.listeners.remove(&id) {
					tracing::debug!(
						id = id.0,
						"dropped a listen stream that missed a notification"
					);
					listener.evicted.cancel();
				}
			}
			Recipient::Session(id) => {
				tracing::debug!(id = id.0, "a session missed a notification");
			}
		}
	}
}

impl SubscriptionHub for InMemorySubscriptionHub {
	fn position(&self) -> u64 {
		self.state().sent
	}

	fn add_listener(
		&self,
		target: Arc<dyn NotificationTarget>,
		filter: &SubscriptionFilter,
		since: u64,
	) -> Listening {
		let mut state = self.state();
		let id = ListenerId(state.next_id());
		let evicted = CancellationToken::new();
		let mut stream = ListenStream {
			target,
			list_changed: filter.resources_list_changed == Some(true),
			uris: filter
				.resource_subscriptions
				.iter()
				.flatten()
				.cloned()
				.collect(),
			evicted: evicted.clone(),
			outbox: self.outbox(Recipient::Listener(id)),
		};
		// What the stream missed is the first content of its outbox, queued under the lock that
		// registers it, so that no notification slips between the two.
		let (list_changed, uris) = state.missed(&stream, since);
		if list_changed {
			stream
				.outbox
				.push(Key::ListChanged, || stream.target.resource_list_changed());
		}
		for uri in uris {
			stream.outbox.push(Key::Updated(uri.clone()), || {
				stream.target.resource_updated(&uri)
			});
		}
		state.listeners.insert(id, stream);
		Listening { id, evicted }
	}

	fn remove_listener(&self, id: ListenerId) {
		self.state().listeners.remove(&id);
	}

	fn open_session(&self, target: Arc<dyn NotificationTarget>, state: SessionState) -> SessionId {
		let mut hub = self.state();
		let id = SessionId(hub.next_id());
		let session = LegacySession {
			target,
			uris: HashSet::new(),
			state,
			outbox: self.outbox(Recipient::Session(id)),
		};
		hub.sessions.insert(id, session);
		id
	}

	fn close_session(&self, id: SessionId) {
		self.state().sessions.remove(&id);
	}

	fn session_state(&self, id: SessionId) -> Option<SessionState> {
		let hub = self.state();
		hub.sessions.get(&id).map(|session| session.state.clone())
	}

	fn subscribe(&self, session: SessionId, uri: &str) {
		if let Some(session) = self.state().sessions.get_mut(&session) {
			session.uris.insert(uri.to_owned());
		}
	}

	fn unsubscribe(&self, session: SessionId, uri: &str) {
		if let Some(session) = self.state().sessions.get_mut(&session) {
			session.uris.remove(uri);
		}
	}

	fn subscribed_uris(&self) -> Vec<String> {
		let state = self.state();
		let listeners = state.listeners.values().flat_map(|listener| &listener.uris);
		let sessions = state.sessions.values().flat_map(|session| &session.uris);
		listeners
			.chain(sessions)
			.cloned()
			.collect::<BTreeSet<_>>()
			.into_iter()
			.collect()
	}

	fn list_changed(&self) {
		let mut state = self.state();
		state.record(Sent::ListChanged);
		let listeners = state.listeners.values_mut();
		for listener in listeners.filter(|listener| listener.list_changed) {
			listener
				.outbox
				.push(Key::ListChanged, || listener.target.resource_list_changed());
		}
		for session in state.sessions.values_mut() {
			session
				.outbox
				.push(Key::ListChanged, || session.target.resource_list_changed());
		}
	}

	fn updated(&self, uri: &str) {
		let mut state = self.state();
		state.record(Sent::Updated(uri.to_owned()));
		let listeners = state.listeners.values_mut();
		for listener in listeners.filter(|listener| listener.uris.contains(uri)) {
			listener.outbox.push(Key::Updated(uri.to_owned()), || {
				listener.target.resource_updated(uri)
			});
		}
		let sessions = state.sessions.values_mut();
		for session in sessions.filter(|session| session.uris.contains(uri)) {
			session.outbox.push(Key::Updated(uri.to_owned()), || {
				session.target.resource_updated(uri)
			});
		}
	}

	fn feed_changed(&self, connected: bool) {
		let mut state = self.state();
		for session in state.sessions.values_mut() {
			session.outbox.push(Key::FeedChanged, || {
				session.state.log.feed_changed(connected)
			});
		}
	}
}
