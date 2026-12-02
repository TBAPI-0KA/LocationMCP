//! The service's events as change notifications.

use std::sync::Arc;

use location_client::{
	events::EventPayload,
	feed::{EventFeed, FeedSignal},
};
use tokio::task::JoinHandle;

use super::SubscriptionHub;
use crate::resources::uri::ResourceUri;

/// Turns the signals of the event feed into notifications through the hub; the one consumer of
/// the feed for notifications, started once per process.
pub struct EventRelay {
	hub: Arc<dyn SubscriptionHub>,
}

impl EventRelay {
	#[must_use]
	pub fn new(hub: Arc<dyn SubscriptionHub>) -> Self {
		Self { hub }
	}

	/// Subscribes to `feed` and relays its signals from a task of its own until the feed stops.
	pub fn spawn(self, feed: &dyn EventFeed) -> JoinHandle<()> {
		let mut signals = feed.subscribe();
		tokio::spawn(async move {
			while let Some(signal) = signals.recv().await {
				self.relay(&signal);
			}
		})
	}

	/// The notifications one signal stands for. A reset means whatever a client holds may be
	/// stale, so the list changes and every URI anyone follows is updated. The connection state
	/// goes to the logs of the legacy sessions.
	pub fn relay(&self, signal: &FeedSignal) {
		let event = match signal {
			FeedSignal::Event(event) => event,
			FeedSignal::Reset => {
				self.hub.list_changed();
				for uri in self.hub.subscribed_uris() {
					self.hub.updated(&uri);
				}
				return;
			}
			FeedSignal::Connected => return self.hub.feed_changed(true),
			FeedSignal::Disconnected => return self.hub.feed_changed(false),
		};
		match &event.payload {
			EventPayload::PlaceCreated(_) => self.hub.list_changed(),
			EventPayload::PlaceUpdated(place) => {
				self.updated(&ResourceUri::Place(place.id.clone()));
			}
			EventPayload::PlaceDeleted(place) => {
				self.updated(&ResourceUri::Place(place.id.clone()));
				self.hub.list_changed();
			}
			EventPayload::JobProgress(job)
			| EventPayload::JobFailed(job)
			| EventPayload::JobCancelled(job) => self.updated(&ResourceUri::Job(job.id.clone())),
			EventPayload::JobCompleted(job) => {
				self.updated(&ResourceUri::Job(job.id.clone()));
				self.updated(&ResourceUri::JobResult(job.id.clone()));
			}
		}
	}

	fn updated(&self, uri: &ResourceUri) {
		self.hub.updated(&uri.to_string());
	}
}
