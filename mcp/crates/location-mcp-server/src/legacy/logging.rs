//! Log messages to legacy sessions: the logger `location-mcp`, at the level each session sets.
//!
//! No message carries the arguments or the results of a call; the tool-call message at `debug`
//! carries the size of the arguments only.

use std::{
	future::{Future, ready},
	sync::{
		Arc,
		atomic::{AtomicU8, Ordering},
	},
};

use async_trait::async_trait;
use futures::future::BoxFuture;
use location_client::{
	conversions::{BatchConversionRequest, ConversionRequest, ConversionResult},
	error::ServiceError,
	jobs::{Job, JobResult},
	measurements::{
		AreaRequest, AreaResult, DestinationRequest, DestinationResult, DistanceRequest,
		DistanceResult,
	},
	places::{NearbyPlaceList, NearbyQuery, Place, PlaceCreate, PlaceList, PlacePatch},
	service::LocationService,
};
use rmcp::{
	Peer, RoleServer,
	model::{JsonObject, LoggingLevel, LoggingMessageNotificationParam, SetLevelRequestParams},
	service::RequestContext,
};
use serde_json::Value;
use tokio::time::Instant;

use super::SessionState;
use crate::{
	batch::{point_noun, watcher::Outcome},
	subscriptions::Undelivered,
};

/// The logger every message names.
pub const LOGGER: &str = "location-mcp";
/// The warning to a session whose call finds the service unreachable.
pub const SERVICE_UNAVAILABLE: &str = "The location service is unavailable.";
/// The warning to every session when the event feed disconnects.
pub const FEED_DISCONNECTED: &str = "The event stream of the location service disconnected; \
	change notifications pause until it connects again.";
/// The warning to every session when the event feed connects.
pub const FEED_CONNECTED: &str = "The event stream of the location service is connected.";
/// The message to a session whose call creates a place.
pub const PLACE_CREATED: &str = "A place was created.";
/// The message to a session whose call updates a place.
pub const PLACE_UPDATED: &str = "A place was updated.";
/// The message to a session whose call deletes a place.
pub const PLACE_DELETED: &str = "A place was deleted.";

/// The parameters of `logging/setLevel`, under a name the handler can use outside this module.
pub type SetLevelParams = SetLevelRequestParams;

/// Where a legacy session's log messages go: `notifications/message` to its client.
///
/// The method returns an owned future rather than being `async`, so that the hub queues it and
/// bounds it with a timeout, as it does notifications.
#[cfg_attr(feature = "mocks", mockall::automock)]
pub trait LogSink: Send + Sync {
	/// Sends `message`; the future ends with [`Undelivered`] when the client is gone.
	fn send(
		&self,
		message: LoggingMessageNotificationParam,
	) -> BoxFuture<'static, Result<(), Undelivered>>;
}

/// The session's peer.
impl LogSink for Peer<RoleServer> {
	fn send(
		&self,
		message: LoggingMessageNotificationParam,
	) -> BoxFuture<'static, Result<(), Undelivered>> {
		let peer = self.clone();
		Box::pin(async move {
			peer.notify_logging_message(message)
				.await
				.map_err(|_| Undelivered)
		})
	}
}

/// The log of a legacy session: its level, `info` until the client sets one, and where its
/// messages go. A message below the level is not sent. Clones share the level.
#[derive(Clone)]
pub struct SessionLog {
	/// The rank of the lowest level sent.
	threshold: Arc<AtomicU8>,
	sink: Arc<dyn LogSink>,
}

impl SessionLog {
	/// The log of a session whose messages go to `sink`, at the level `info`.
	#[must_use]
	pub fn new(sink: Arc<dyn LogSink>) -> Self {
		Self {
			threshold: Arc::new(AtomicU8::new(rank(LoggingLevel::Info))),
			sink,
		}
	}

	/// `logging/setLevel`: from now on the session receives the messages at the level it names
	/// and above.
	pub fn set_level(&self, params: &SetLevelParams) {
		self.threshold.store(rank(params.level), Ordering::Relaxed);
	}

	/// `debug`: a tool call, with the size of its arguments as sent, in bytes.
	pub async fn tool_called(&self, tool: &str, arguments: Option<&JsonObject>) {
		let size = arguments
			.and_then(|arguments| serde_json::to_vec(arguments).ok())
			.map_or(0, |bytes| bytes.len());
		let text = format!("Tool call `{tool}` with {size} bytes of arguments.");
		self.tell(LoggingLevel::Debug, text).await;
	}

	/// Runs `job`, which submits a batch of `points` points and follows its job, and tells the
	/// session at `info` when it submits the job and when the job ends, with the duration; when
	/// the service cannot be reached, it tells the session that instead.
	///
	/// # Errors
	/// Those of `job`.
	pub async fn job<F>(&self, points: usize, job: F) -> Result<Outcome, ServiceError>
	where
		F: Future<Output = Result<Outcome, ServiceError>>,
	{
		let text = format!("Submitting a batch job of {points} {}.", point_noun(points));
		self.tell(LoggingLevel::Info, text).await;
		let started = Instant::now();
		let outcome = job.await;
		match &outcome {
			Ok(ended) => {
				let text = format!(
					"The batch job of {points} {} {} after {} ms.",
					point_noun(points),
					ended_as(ended),
					started.elapsed().as_millis()
				);
				self.tell(LoggingLevel::Info, text).await;
			}
			Err(error) if is_outage(error) => self.service_unavailable().await,
			Err(_) => {}
		}
		outcome
	}

	/// `warning`: the service cannot be reached during this session's call.
	pub async fn service_unavailable(&self) {
		self.tell(LoggingLevel::Warning, SERVICE_UNAVAILABLE).await;
	}

	/// `warning`: the event feed disconnected, or connected. The hub queues it for every session, as
	/// it does notifications.
	pub fn feed_changed(&self, connected: bool) -> BoxFuture<'static, Result<(), Undelivered>> {
		let text = if connected {
			FEED_CONNECTED
		} else {
			FEED_DISCONNECTED
		};
		self.send(LoggingLevel::Warning, text)
	}

	/// Sends `text` at `level`, unless the level is below the session's.
	fn send(
		&self,
		level: LoggingLevel,
		text: impl Into<String>,
	) -> BoxFuture<'static, Result<(), Undelivered>> {
		if rank(level) < self.threshold.load(Ordering::Relaxed) {
			return Box::pin(ready(Ok(())));
		}
		let message = LoggingMessageNotificationParam::new(level, Value::String(text.into()))
			.with_logger(LOGGER);
		self.sink.send(message)
	}

	/// A message within a call: a client that is gone takes none, and the call goes on.
	async fn tell(&self, level: LoggingLevel, text: impl Into<String>) {
		let _ = self.send(level, text).await;
	}
}

/// The location service as one legacy call uses it: the call's session is told when the service
/// cannot be reached, and when the call creates, updates or deletes a place.
pub struct ReportingService {
	service: Arc<dyn LocationService>,
	log: SessionLog,
}

impl ReportingService {
	/// `service`, reporting to `log`.
	#[must_use]
	pub fn new(service: Arc<dyn LocationService>, log: SessionLog) -> Self {
		Self { service, log }
	}

	/// Passes `result` on, after telling the session `change` when it succeeded, or that the
	/// service cannot be reached.
	async fn report<T: Send>(
		&self,
		result: Result<T, ServiceError>,
		change: Option<&'static str>,
	) -> Result<T, ServiceError> {
		match (&result, change) {
			(Ok(_), Some(change)) => self.log.tell(LoggingLevel::Info, change).await,
			(Err(error), _) if is_outage(error) => self.log.service_unavailable().await,
			_ => {}
		}
		result
	}
}

#[async_trait]
impl LocationService for ReportingService {
	async fn convert(&self, request: &ConversionRequest) -> Result<ConversionResult, ServiceError> {
		self.report(self.service.convert(request).await, None).await
	}

	async fn distance(&self, request: &DistanceRequest) -> Result<DistanceResult, ServiceError> {
		self.report(self.service.distance(request).await, None)
			.await
	}

	async fn destination(
		&self,
		request: &DestinationRequest,
	) -> Result<DestinationResult, ServiceError> {
		self.report(self.service.destination(request).await, None)
			.await
	}

	async fn area(&self, request: &AreaRequest) -> Result<AreaResult, ServiceError> {
		self.report(self.service.area(request).await, None).await
	}

	async fn list_places(
		&self,
		limit: u32,
		cursor: Option<String>,
	) -> Result<PlaceList, ServiceError> {
		self.report(self.service.list_places(limit, cursor).await, None)
			.await
	}

	async fn get_place(&self, id: &str) -> Result<Place, ServiceError> {
		self.report(self.service.get_place(id).await, None).await
	}

	async fn create_place(&self, place: &PlaceCreate) -> Result<Place, ServiceError> {
		let result = self.service.create_place(place).await;
		self.report(result, Some(PLACE_CREATED)).await
	}

	async fn update_place(&self, id: &str, patch: &PlacePatch) -> Result<Place, ServiceError> {
		let result = self.service.update_place(id, patch).await;
		self.report(result, Some(PLACE_UPDATED)).await
	}

	async fn delete_place(&self, id: &str) -> Result<(), ServiceError> {
		let result = self.service.delete_place(id).await;
		self.report(result, Some(PLACE_DELETED)).await
	}

	async fn nearby_places(&self, query: &NearbyQuery) -> Result<NearbyPlaceList, ServiceError> {
		self.report(self.service.nearby_places(query).await, None)
			.await
	}

	async fn submit_batch(&self, request: &BatchConversionRequest) -> Result<Job, ServiceError> {
		self.report(self.service.submit_batch(request).await, None)
			.await
	}

	async fn get_job(&self, id: &str) -> Result<Job, ServiceError> {
		self.report(self.service.get_job(id).await, None).await
	}

	async fn job_result(&self, id: &str) -> Result<JobResult, ServiceError> {
		self.report(self.service.job_result(id).await, None).await
	}

	async fn cancel_job(&self, id: &str) -> Result<Job, ServiceError> {
		self.report(self.service.cancel_job(id).await, None).await
	}
}

/// The service a tool call uses: `service` itself, or for a legacy call the [`ReportingService`]
/// over it that tells the call's session.
#[must_use]
pub fn service_for(
	service: &Arc<dyn LocationService>,
	context: &RequestContext<RoleServer>,
) -> Arc<dyn LocationService> {
	match SessionState::of(context) {
		Some(session) => Arc::new(ReportingService::new(Arc::clone(service), session.log)),
		None => Arc::clone(service),
	}
}

/// The service could not be reached, or did not answer in time.
fn is_outage(error: &ServiceError) -> bool {
	matches!(error, ServiceError::Unavailable | ServiceError::Timeout)
}

/// How a batch job ended, in the words of its message.
fn ended_as(outcome: &Outcome) -> &'static str {
	match outcome {
		Outcome::Completed(_) => "completed",
		Outcome::Failed(_) => "failed",
		Outcome::Cancelled(_) => "was cancelled",
		Outcome::Abandoned => "was cancelled with its call",
	}
}

/// The levels from `debug`, the lowest, to `emergency`.
fn rank(level: LoggingLevel) -> u8 {
	match level {
		LoggingLevel::Debug => 0,
		LoggingLevel::Info => 1,
		LoggingLevel::Notice => 2,
		LoggingLevel::Warning => 3,
		LoggingLevel::Error => 4,
		LoggingLevel::Critical => 5,
		LoggingLevel::Alert => 6,
		LoggingLevel::Emergency => 7,
	}
}
