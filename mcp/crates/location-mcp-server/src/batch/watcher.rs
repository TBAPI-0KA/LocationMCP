//! Following the job of a call that answers when its job ends.

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use futures::future::BoxFuture;
use location_client::{
	conversions::BatchConversionRequest,
	error::ServiceError,
	events::EventPayload,
	feed::{EventFeed, FeedSignal},
	jobs::{Job, JobStatus},
	service::LocationService,
};
use tokio::time::{Instant, MissedTickBehavior, interval_at};
use tokio_util::sync::CancellationToken;

use super::cancel_job;

/// Receives the job whenever more of its points are converted. The watcher awaits each report
/// before it goes on, so the reports arrive in order, but gives up on a report when the call is
/// cancelled meanwhile.
pub type Progress = Arc<dyn Fn(Job) -> BoxFuture<'static, ()> + Send + Sync>;

/// How a followed job ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
	Completed(Job),
	/// The job failed; it carries the reason.
	Failed(Job),
	/// The job was cancelled in the service, not by this call.
	Cancelled(Job),
	/// The call was cancelled, and with it the job, unless the job had already finished.
	Abandoned,
}

/// Follows the job of a call that answers when the job ends.
#[cfg_attr(feature = "mocks", mockall::automock)]
#[async_trait]
pub trait JobWatcher: Send + Sync {
	/// Submits `request` and follows its job until the job ends, reporting each increase of its
	/// `processed` points to `progress`. When `cancel` fires first, the job is cancelled in the
	/// service and the outcome is [`Outcome::Abandoned`].
	///
	/// # Errors
	/// When the service rejects the request, or fails while the job runs other than by being
	/// unreachable, which the watcher waits out. A job the watcher stops following that way is
	/// cancelled too, as far as the service lets it.
	async fn run(
		&self,
		request: &BatchConversionRequest,
		progress: Progress,
		cancel: CancellationToken,
	) -> Result<Outcome, ServiceError>;
}

/// [`JobWatcher`] over the service and its event feed.
///
/// It submits the job, subscribes to the feed and then reads the job, so an event published
/// between the subscription and the read is not lost, and one published before the subscription is
/// covered by the read. While the feed is up it follows the job's events. While the feed is down,
/// after it resets, and until a first signal tells its state, it reads the job every poll interval;
/// `Connected` and `Reset` also trigger one read at once.
pub struct FeedJobWatcher {
	service: Arc<dyn LocationService>,
	feed: Arc<dyn EventFeed>,
	poll_interval: Duration,
}

impl FeedJobWatcher {
	/// `poll_interval` is how often the job is read while the feed cannot be trusted.
	#[must_use]
	pub fn new(
		service: Arc<dyn LocationService>,
		feed: Arc<dyn EventFeed>,
		poll_interval: Duration,
	) -> Self {
		Self {
			service,
			feed,
			poll_interval,
		}
	}
}

/// What the watcher knows of the feed. A new subscriber is not told the state, so it starts
/// unknown; an event proves the feed up, which is what tells `Unknown` from `Down`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FeedState {
	Unknown,
	Up,
	/// Disconnected, or reset: polled until the feed connects again.
	Down,
}

#[async_trait]
impl JobWatcher for FeedJobWatcher {
	async fn run(
		&self,
		request: &BatchConversionRequest,
		progress: Progress,
		cancel: CancellationToken,
	) -> Result<Outcome, ServiceError> {
		let job = self.service.submit_batch(request).await?;
		let mut followed = Followed {
			service: self.service.as_ref(),
			id: job.id,
			reported: 0,
			progress,
			cancel,
		};
		let outcome = self.follow(&mut followed).await;
		if outcome.is_err() {
			// The call ends, and the job it no longer follows goes with it.
			followed.cancel_job().await;
		}
		outcome
	}
}

impl FeedJobWatcher {
	/// Follows the job until it ends or the call is cancelled.
	async fn follow(&self, followed: &mut Followed<'_>) -> Result<Outcome, ServiceError> {
		let mut signals = self.feed.subscribe();
		if let Some(outcome) = followed.read().await? {
			return Ok(outcome);
		}
		let mut feed = FeedState::Unknown;
		let mut feed_open = true;
		let mut ticks = interval_at(Instant::now() + self.poll_interval, self.poll_interval);
		ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
		loop {
			let outcome = tokio::select! {
				biased;
				() = followed.cancel.cancelled() => {
					followed.cancel_job().await;
					return Ok(Outcome::Abandoned);
				}
				signal = signals.recv(), if feed_open => match signal {
					Some(FeedSignal::Event(event)) => {
						if feed == FeedState::Unknown {
							feed = FeedState::Up;
						}
						followed.event(event.payload).await
					}
					Some(FeedSignal::Connected) => {
						feed = FeedState::Up;
						followed.read().await?
					}
					Some(FeedSignal::Reset) => {
						feed = FeedState::Down;
						followed.read().await?
					}
					Some(FeedSignal::Disconnected) => {
						feed = FeedState::Down;
						None
					}
					// The feed stopped for good; reading the job is all that is left.
					None => {
						feed_open = false;
						feed = FeedState::Down;
						None
					}
				},
				_ = ticks.tick(), if feed != FeedState::Up => followed.read().await?,
			};
			if let Some(outcome) = outcome {
				return Ok(outcome);
			}
		}
	}
}

/// The job being followed, the progress reported so far, and the cancellation of the call.
struct Followed<'a> {
	service: &'a dyn LocationService,
	id: String,
	reported: u64,
	progress: Progress,
	cancel: CancellationToken,
}

impl Followed<'_> {
	/// Reads the job; an unreachable service is waited out, since the job goes on in the service.
	async fn read(&mut self) -> Result<Option<Outcome>, ServiceError> {
		match self.service.get_job(&self.id).await {
			Ok(job) => Ok(self.update(job).await),
			Err(ServiceError::Unavailable | ServiceError::Timeout) => Ok(None),
			Err(error) => Err(error),
		}
	}

	async fn event(&mut self, payload: EventPayload) -> Option<Outcome> {
		match payload {
			EventPayload::JobProgress(job)
			| EventPayload::JobCompleted(job)
			| EventPayload::JobFailed(job)
			| EventPayload::JobCancelled(job)
				if job.id == self.id =>
			{
				self.update(job).await
			}
			_ => None,
		}
	}

	/// The outcome of a job that ended; for one that runs, reports its progress when it grew, so the
	/// reported values strictly increase.
	async fn update(&mut self, job: Job) -> Option<Outcome> {
		match job.status {
			JobStatus::Completed => Some(Outcome::Completed(job)),
			JobStatus::Failed => Some(Outcome::Failed(job)),
			JobStatus::Cancelled => Some(Outcome::Cancelled(job)),
			JobStatus::Queued | JobStatus::Running => {
				if job.processed > self.reported {
					self.reported = job.processed;
					// A client that stops taking progress must not hide the cancellation of its call.
					tokio::select! {
						() = (self.progress)(job) => {}
						() = self.cancel.cancelled() => {}
					}
				}
				None
			}
		}
	}

	/// Cancels the job, as far as the service lets it; one that has already finished stays as it
	/// is.
	async fn cancel_job(&self) {
		if let Err(error) = cancel_job(self.service, &self.id).await {
			tracing::warn!(%error, job = %self.id, "cannot cancel the job of a call that stops following it");
		}
	}
}
