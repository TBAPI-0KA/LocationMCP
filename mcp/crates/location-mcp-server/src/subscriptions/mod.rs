//! Change notifications: the hub that holds every listener, the targets it sends to, and the relay
//! that turns the service's events into notifications.
//!
//! A 2026-07-28 client listens with `subscriptions/listen`; a client of an earlier revision
//! subscribes per session with `resources/subscribe`. Both kinds of listener live in one
//! [`SubscriptionHub`] that every handler clone shares, and [`relay::EventRelay`] feeds it.

pub mod hub;
pub mod relay;

use std::sync::Arc;

use futures::future::BoxFuture;
use rmcp::{
	Peer, RoleServer,
	model::{ResourceUpdatedNotificationParam, SubscriptionFilter},
	service::SubscriptionSink,
};
use tokio_util::sync::CancellationToken;

use crate::{legacy::SessionState, resources::uri::ResourceUri};

/// A listen stream the hub holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ListenerId(u64);

/// A legacy session the hub holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionId(u64);

/// A registered listen stream.
#[derive(Debug, Clone)]
pub struct Listening {
	pub id: ListenerId,
	/// Cancelled when the hub drops the stream because a notification failed or timed out, so the
	/// stream can end and its client listen again.
	pub evicted: CancellationToken,
}

/// A notification that did not reach its listener, which is gone or did not take it in time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the notification did not reach its listener")]
pub struct Undelivered;

/// Where the hub sends: the listen stream of a 2026-07-28 client, or the session of a client of
/// an earlier revision.
///
/// Each method returns an owned future rather than being `async`, so that the hub queues it for
/// the recipient and bounds it with a timeout, and a test double can stand for a listener that
/// never answers.
#[cfg_attr(feature = "mocks", mockall::automock)]
pub trait NotificationTarget: Send + Sync {
	/// Sends `notifications/resources/list_changed`.
	fn resource_list_changed(&self) -> BoxFuture<'static, Result<(), Undelivered>>;

	/// Sends `notifications/resources/updated` for `uri`.
	fn resource_updated(&self, uri: &str) -> BoxFuture<'static, Result<(), Undelivered>>;
}

/// The listeners of change notifications, shared by every handler clone: the listen streams of
/// 2026-07-28 clients and the sessions of earlier revisions, with what those keep for the
/// deprecated features. Nothing here waits for a client: a notification is queued for each of its
/// recipients and sent from there.
#[cfg_attr(feature = "mocks", mockall::automock)]
pub trait SubscriptionHub: Send + Sync {
	/// The hub's position: how many notifications it has sent so far.
	fn position(&self) -> u64;

	/// Registers a listen stream, which receives what `filter`, as acknowledged, accepts. The
	/// stream is first sent what it accepts of the notifications sent after the position `since`,
	/// each once, so a stream registered with the position taken before its acknowledgement misses
	/// nothing sent in between.
	fn add_listener(
		&self,
		target: Arc<dyn NotificationTarget>,
		filter: &SubscriptionFilter,
		since: u64,
	) -> Listening;

	/// Removes a listen stream; nothing more is sent to it.
	fn remove_listener(&self, id: ListenerId);

	/// Registers the session of a client of an earlier revision, subscribed to nothing yet, with
	/// what it keeps for the deprecated features.
	fn open_session(&self, target: Arc<dyn NotificationTarget>, state: SessionState) -> SessionId;

	/// Removes a session; nothing more is sent to it.
	fn close_session(&self, id: SessionId);

	/// What a session keeps for the deprecated features; `None` once it is removed.
	fn session_state(&self, id: SessionId) -> Option<SessionState>;

	/// Adds `uri` to the URIs the session follows.
	fn subscribe(&self, session: SessionId, uri: &str);

	/// Removes `uri` from the URIs the session follows.
	fn unsubscribe(&self, session: SessionId, uri: &str);

	/// Every URI that a listen stream or a session follows, each once.
	fn subscribed_uris(&self) -> Vec<String>;

	/// Sends `notifications/resources/list_changed` to every listen stream that accepted it and
	/// to every session.
	fn list_changed(&self);

	/// Sends `notifications/resources/updated` for `uri` to every listen stream and session that
	/// follows it.
	fn updated(&self, uri: &str);

	/// Tells every session, in its log, that the event feed disconnected or, with `connected`,
	/// that it connected.
	fn feed_changed(&self, connected: bool);
}

/// The part of a `subscriptions/listen` filter the server honors: `resourcesListChanged`, and
/// the resource URIs that match a template. The tool and prompt lists are fixed per build, so
/// their changes never fire, and a URI outside the templates would never be notified.
#[must_use]
pub fn accepted_filter(requested: &SubscriptionFilter) -> SubscriptionFilter {
	let mut accepted = SubscriptionFilter::new();
	accepted.resources_list_changed = requested.resources_list_changed;
	accepted.resource_subscriptions = requested.resource_subscriptions.as_ref().map(|uris| {
		uris.iter()
			.filter(|uri| uri.parse::<ResourceUri>().is_ok())
			.cloned()
			.collect()
	});
	accepted
}

/// A listen stream: rmcp's sink filters by the acknowledged filter and tags each notification
/// with the subscription id.
impl NotificationTarget for SubscriptionSink {
	fn resource_list_changed(&self) -> BoxFuture<'static, Result<(), Undelivered>> {
		let sink = self.clone();
		Box::pin(async move {
			sink.notify_resource_list_changed()
				.await
				.map_err(|_| Undelivered)
		})
	}

	fn resource_updated(&self, uri: &str) -> BoxFuture<'static, Result<(), Undelivered>> {
		let (sink, uri) = (self.clone(), uri.to_owned());
		Box::pin(async move {
			sink.notify_resource_updated(uri)
				.await
				.map_err(|_| Undelivered)
		})
	}
}

/// A legacy session, through its peer.
impl NotificationTarget for Peer<RoleServer> {
	fn resource_list_changed(&self) -> BoxFuture<'static, Result<(), Undelivered>> {
		let peer = self.clone();
		Box::pin(async move {
			peer.notify_resource_list_changed()
				.await
				.map_err(|_| Undelivered)
		})
	}

	fn resource_updated(&self, uri: &str) -> BoxFuture<'static, Result<(), Undelivered>> {
		let peer = self.clone();
		let notification = ResourceUpdatedNotificationParam::new(uri);
		Box::pin(async move {
			peer.notify_resource_updated(notification)
				.await
				.map_err(|_| Undelivered)
		})
	}
}
