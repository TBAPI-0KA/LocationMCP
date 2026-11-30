//! The service's events: changes to places and jobs, numbered in the order of the stream.

use crate::{jobs::Job, places::Place};

/// An event of the service's stream.
#[derive(Debug, Clone, PartialEq)]
pub struct ServiceEvent {
	/// Increases with every event, across restarts of the service too.
	pub id: u64,
	pub payload: EventPayload,
}

/// What changed: the event type with its data. A deletion carries the place as it was; a job
/// event carries the job as `GET /api/v1/jobs/{id}` answers it.
#[derive(Debug, Clone, PartialEq)]
pub enum EventPayload {
	/// `place.created`
	PlaceCreated(Place),
	/// `place.updated`
	PlaceUpdated(Place),
	/// `place.deleted`
	PlaceDeleted(Place),
	/// `job.progress`
	JobProgress(Job),
	/// `job.completed`
	JobCompleted(Job),
	/// `job.failed`
	JobFailed(Job),
	/// `job.cancelled`
	JobCancelled(Job),
}
