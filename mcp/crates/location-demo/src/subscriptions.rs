//! Following resources: one `subscriptions/listen` stream on 2026-07-28, `resources/subscribe` on
//! 2025-11-25.

use std::{collections::BTreeSet, sync::Arc};

use futures::StreamExt;
use rmcp::model::{ServerNotification, SubscriptionFilter};
use tokio::{
	sync::{Mutex, mpsc},
	task::JoinHandle,
};

use crate::{
	connection::{Connection, Listening},
	render,
	session::Outcome,
	terminal::Terminal,
};

/// What a listen stream that ends prints before the host listens again.
pub const LISTENING_AGAIN: &str = "The listen stream ended; listening again.";

/// The resources the session follows. On 2026-07-28 a task prints the notifications of one listen
/// stream, with the list changes and the followed URIs. A change of the set opens a stream with the
/// new set before the current one is cancelled, so that no change falls between the two, and a
/// stream that ends without being cancelled is opened again with the same set. On 2025-11-25 the
/// set goes to the server with `resources/subscribe` and `resources/unsubscribe`, and
/// [`DemoClient`](crate::client::DemoClient) prints the changes.
pub struct Subscriptions {
	connection: Arc<dyn Connection>,
	terminal: Arc<dyn Terminal>,
	/// The set changes one command at a time.
	state: Mutex<State>,
}

#[derive(Default)]
struct State {
	uris: BTreeSet<String>,
	/// On 2026-07-28, from the first stream on.
	reader: Option<Reader>,
}

/// The task that prints the notifications of the current stream, and the channel that hands it the
/// next stream.
struct Reader {
	next: mpsc::UnboundedSender<Listening>,
	task: JoinHandle<()>,
}

impl Subscriptions {
	#[must_use]
	pub fn new(connection: Arc<dyn Connection>, terminal: Arc<dyn Terminal>) -> Self {
		Self {
			connection,
			terminal,
			state: Mutex::new(State::default()),
		}
	}

	/// On 2026-07-28, opens the listen stream with the list changes and the followed URIs, as the
	/// interactive session does at connection. On 2025-11-25 there is nothing to open: the server
	/// sends the list changes from the handshake on.
	pub async fn listen(&self) -> Outcome {
		if self.legacy() {
			return Outcome::Succeeded;
		}
		let mut state = self.state.lock().await;
		match self.connection.listen(filter(&state.uris)).await {
			Ok(listening) => {
				self.follow(&mut state, listening);
				Outcome::Succeeded
			}
			Err(error) => self.fail(&format!(
				"Listening failed: {}",
				render::service_error(&error)
			)),
		}
	}

	/// Follows `uri`. A URI already followed, or one the server refuses, stays as it was.
	pub async fn subscribe(&self, uri: &str) -> Outcome {
		let mut state = self.state.lock().await;
		if state.uris.contains(uri) {
			return self.fail(&format!("Already subscribed to {uri}; nothing was sent."));
		}
		if self.legacy() {
			if let Err(error) = self.connection.subscribe(uri).await {
				return self.fail(&render::service_error(&error));
			}
		} else {
			let mut uris = state.uris.clone();
			uris.insert(uri.to_owned());
			let listening = match self.connection.listen(filter(&uris)).await {
				Ok(listening) => listening,
				Err(error) => return self.fail(&render::service_error(&error)),
			};
			let followed = listening
				.acknowledged
				.resource_subscriptions
				.as_ref()
				.is_some_and(|followed| followed.iter().any(|followed| followed == uri));
			if !followed {
				// The new stream drops, and the current one goes on.
				return self.fail(&format!("The server does not follow {uri}."));
			}
			self.follow(&mut state, listening);
		}
		state.uris.insert(uri.to_owned());
		self.terminal.print(&format!("Subscribed to {uri}."));
		Outcome::Succeeded
	}

	/// Stops following `uri`. A URI not followed stays as it was.
	pub async fn unsubscribe(&self, uri: &str) -> Outcome {
		let mut state = self.state.lock().await;
		if !state.uris.contains(uri) {
			return self.fail(&format!("Not subscribed to {uri}; nothing was sent."));
		}
		if self.legacy() {
			if let Err(error) = self.connection.unsubscribe(uri).await {
				return self.fail(&render::service_error(&error));
			}
		} else {
			let mut uris = state.uris.clone();
			uris.remove(uri);
			match self.connection.listen(filter(&uris)).await {
				Ok(listening) => self.follow(&mut state, listening),
				Err(error) => return self.fail(&render::service_error(&error)),
			}
		}
		state.uris.remove(uri);
		self.terminal.print(&format!("Unsubscribed from {uri}."));
		Outcome::Succeeded
	}

	/// Cancels the listen stream, so that closing the connection does not open it again.
	pub async fn close(&self) {
		let reader = self.state.lock().await.reader.take();
		if let Some(reader) = reader {
			reader.task.abort();
			// The task ends cancelled, having dropped its stream.
			let _ = reader.task.await;
		}
	}

	/// Makes `listening` the current stream, which cancels the one before.
	fn follow(&self, state: &mut State, listening: Listening) {
		if let Some(reader) = &state.reader {
			// The reader runs until `close`.
			let _ = reader.next.send(listening);
		} else {
			let (next, streams) = mpsc::unbounded_channel();
			let task = tokio::spawn(read(
				listening,
				streams,
				Arc::clone(&self.connection),
				Arc::clone(&self.terminal),
			));
			state.reader = Some(Reader { next, task });
		}
	}

	fn legacy(&self) -> bool {
		self.connection.server().protocol_version.has_initialize()
	}

	fn fail(&self, problem: &str) -> Outcome {
		self.terminal.print(problem);
		Outcome::Failed
	}
}

/// The list changes, and the updates of `uris`.
fn filter(uris: &BTreeSet<String>) -> SubscriptionFilter {
	let filter = SubscriptionFilter::builder().resources_list_changed();
	if uris.is_empty() {
		filter.build()
	} else {
		filter.resource_subscriptions(uris.iter().cloned()).build()
	}
}

/// Prints the changes of the current stream until the channel of streams closes. A new stream
/// replaces the current one; a stream that ends is opened again with what the server followed of
/// it. When that fails, the reader waits for the next stream.
async fn read(
	first: Listening,
	mut streams: mpsc::UnboundedReceiver<Listening>,
	connection: Arc<dyn Connection>,
	terminal: Arc<dyn Terminal>,
) {
	let mut current = Some(first);
	loop {
		tokio::select! {
			next = streams.recv() => match next {
				Some(next) => current = Some(next),
				None => return,
			},
			notification = notification(current.as_mut()) => {
				if let Some(notification) = notification {
					if let Some(change) = change(&notification) {
						terminal.print(&change);
					}
				} else if let Some(ended) = current.take() {
					terminal.print(LISTENING_AGAIN);
					match connection.listen(ended.acknowledged).await {
						Ok(again) => current = Some(again),
						Err(error) => terminal.print(&format!(
							"Listening failed: {}",
							render::service_error(&error)
						)),
					}
				}
			}
		}
	}
}

/// The next notification of `listening`, or `None` once it has ended; without a stream, never.
async fn notification(listening: Option<&mut Listening>) -> Option<ServerNotification> {
	match listening {
		Some(listening) => listening.notifications.next().await,
		None => std::future::pending().await,
	}
}

/// What a notification of the stream prints.
fn change(notification: &ServerNotification) -> Option<String> {
	match notification {
		ServerNotification::ResourceUpdatedNotification(updated) => {
			Some(render::resource_updated(&updated.params.uri))
		}
		ServerNotification::ResourceListChangedNotification(_) => {
			Some(render::RESOURCE_LIST_CHANGED.to_owned())
		}
		_ => None,
	}
}
