//! Cancelling a running command, which Ctrl+C does while the command runs.

use std::{convert::Infallible, future::Future};

use tokio_util::sync::{CancellationToken, WaitForCancellationFuture};

/// The cancellation of one command. The first trigger cancels the command; the second stops the
/// following of a task whose cancellation the host has asked, and leaves the task to the server.
#[derive(Debug, Clone, Default)]
pub struct Cancellation {
	cancelled: CancellationToken,
	stopped: CancellationToken,
}

impl Cancellation {
	#[must_use]
	pub fn new() -> Self {
		Self::default()
	}

	/// The first trigger cancels; the next one stops.
	pub fn trigger(&self) {
		if self.cancelled.is_cancelled() {
			self.stopped.cancel();
		} else {
			self.cancelled.cancel();
		}
	}

	/// Whether the command is cancelled.
	#[must_use]
	pub fn is_cancelled(&self) -> bool {
		self.cancelled.is_cancelled()
	}

	/// Completes at the first trigger.
	pub fn cancelled(&self) -> WaitForCancellationFuture<'_> {
		self.cancelled.cancelled()
	}

	/// Completes at the second trigger.
	pub fn stopped(&self) -> WaitForCancellationFuture<'_> {
		self.stopped.cancelled()
	}

	/// Awaits `command`, with each Ctrl+C until it ends triggering this cancellation.
	pub async fn on_ctrl_c<F: Future>(&self, command: F) -> F::Output {
		tokio::select! {
			output = command => output,
			never = self.ctrl_c() => match never {},
		}
	}

	async fn ctrl_c(&self) -> Infallible {
		while tokio::signal::ctrl_c().await.is_ok() {
			self.trigger();
		}
		// Ctrl+C cannot be watched, and the command runs to its end.
		std::future::pending().await
	}
}
