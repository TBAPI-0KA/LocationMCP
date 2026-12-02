//! Batch conversions as service jobs, followed two ways: as a task of the Tasks extension, whose id
//! is the job's, or by a call that answers when its job ends.
//!
//! [`watcher`] follows a job for such a call, [`task`] maps a job to a task and answers the task
//! methods, and [`result`] builds the tool result of a finished job.

pub mod result;
pub mod task;
pub mod watcher;

use std::{sync::Arc, time::Duration};

use location_client::{
	conversions::ConvertedPoint,
	error::ServiceError,
	jobs::{Job, JobStatus},
	problems::JOB_FINISHED,
	service::LocationService,
};

use crate::files::FileAccess;
use watcher::JobWatcher;

/// What the batch tools and the task methods need besides the location service; the composition
/// root builds it once.
#[derive(Clone)]
pub struct Batches {
	/// Reads the files of `convert_file`.
	pub files: Arc<dyn FileAccess>,
	/// Follows the job of a call that answers when the job ends.
	pub watcher: Arc<dyn JobWatcher>,
	/// The interval a task suggests to poll at, `[tasks] poll_interval_ms`.
	pub poll_interval: Duration,
}

/// Progress in words, as a task's status message and a progress notification carry it.
#[must_use]
pub fn converted(job: &Job) -> String {
	format!(
		"Converted {} of {} {}",
		job.processed,
		job.total,
		point_noun(job.total)
	)
}

/// The noun that follows a count of points: "point" after 1, "points" after any other count.
#[must_use]
pub fn point_noun<N: Copy + PartialEq + From<u8>>(count: N) -> &'static str {
	if count == N::from(1) {
		"point"
	} else {
		"points"
	}
}

/// Cancels the job `id`. A job that has already completed or failed stays as it is, which is no
/// failure.
///
/// # Errors
/// When the service fails otherwise, an id that is no job's included.
pub async fn cancel_job(service: &dyn LocationService, id: &str) -> Result<(), ServiceError> {
	match service.cancel_job(id).await {
		Ok(_) => Ok(()),
		Err(ServiceError::Problem(problem)) if problem.problem_type == JOB_FINISHED => Ok(()),
		Err(error) => Err(error),
	}
}

/// The converted points of a completed job of at most [`result::INLINE_POINTS`] points, read from
/// the service; `None` for any other job.
///
/// # Errors
/// When the service fails to answer the result.
pub async fn inline_points(
	service: &dyn LocationService,
	job: &Job,
) -> Result<Option<Vec<ConvertedPoint>>, ServiceError> {
	if job.status != JobStatus::Completed || job.total > result::INLINE_POINTS {
		return Ok(None);
	}
	let result = service.job_result(&job.id).await?;
	Ok(Some(result.points))
}
