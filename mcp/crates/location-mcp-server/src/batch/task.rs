//! Batch jobs as tasks of the Tasks extension. The task id is the job id and the service keeps the
//! job, so a task needs nothing in the server's memory and outlives a restart of the server.

use std::time::Duration;

use location_client::{
	conversions::ConvertedPoint,
	error::ServiceError,
	jobs::{Job, JobStatus},
	service::LocationService,
};
use rmcp::{
	ErrorData,
	model::{
		CallToolResult, CreateTaskResult, DetailedTask, GetTaskResult, Task, TaskPayload,
		TaskStatus,
	},
};
use serde_json::Value;

use super::{cancel_job, converted, inline_points, result};
use crate::resources::{service_error, unknown_id_error};

/// The status message of a task just created.
pub const QUEUED: &str = "Queued";

/// The answer to a call that created `job`: a working task, "Queued", without a time to live
/// because the service keeps its jobs, suggesting `poll_interval`.
#[must_use]
pub fn created(job: &Job, poll_interval: Duration) -> CreateTaskResult {
	CreateTaskResult::new(task(job, poll_interval).with_status_message(QUEUED))
}

/// The task `job` stands for: working with its progress while queued or running; completed with
/// the tool result once completed, `points` being the converted points it carries; completed with
/// an `isError` result once failed, since the extension keeps `failed` for protocol errors; and
/// cancelled once cancelled.
#[must_use]
pub fn detailed(
	job: &Job,
	points: Option<Vec<ConvertedPoint>>,
	poll_interval: Duration,
) -> DetailedTask {
	let task = task(job, poll_interval);
	match job.status {
		JobStatus::Queued | JobStatus::Running => DetailedTask::new(
			task.with_status_message(converted(job)),
			TaskPayload::Working,
		),
		JobStatus::Completed => completed(task, &result::completed(job, points)),
		JobStatus::Failed => completed(task, &result::failed(job)),
		JobStatus::Cancelled => DetailedTask::new(task, TaskPayload::Cancelled),
	}
}

/// `tasks/get`: the task of the job `id`.
///
/// # Errors
/// `-32602` for an id that is no job's; `-32603` when the service fails.
pub async fn get(
	service: &dyn LocationService,
	id: &str,
	poll_interval: Duration,
) -> Result<GetTaskResult, ErrorData> {
	let job = service
		.get_job(id)
		.await
		.map_err(|error| task_error(&error, id))?;
	let points = inline_points(service, &job)
		.await
		.map_err(|error| service_error(&error))?;
	Ok(GetTaskResult::new(detailed(&job, points, poll_interval)))
}

/// `tasks/cancel`: cancels the job `id`. A job that has already completed or failed stays as it
/// is, and so does its task.
///
/// # Errors
/// `-32602` for an id that is no job's; `-32603` when the service fails.
pub async fn cancel(service: &dyn LocationService, id: &str) -> Result<(), ErrorData> {
	cancel_job(service, id)
		.await
		.map_err(|error| task_error(&error, id))
}

/// `tasks/update`: these tasks never ask for input, so the responses are ignored once the task is
/// known.
///
/// # Errors
/// `-32602` for an id that is no job's; `-32603` when the service fails.
pub async fn update(service: &dyn LocationService, id: &str) -> Result<(), ErrorData> {
	service
		.get_job(id)
		.await
		.map(|_| ())
		.map_err(|error| task_error(&error, id))
}

fn task(job: &Job, poll_interval: Duration) -> Task {
	Task::new(
		&job.id,
		TaskStatus::Working,
		&job.created_at,
		&job.updated_at,
	)
	.with_poll_interval_ms(u64::try_from(poll_interval.as_millis()).unwrap_or(u64::MAX))
}

fn completed(task: Task, result: &CallToolResult) -> DetailedTask {
	let Ok(Value::Object(result)) = serde_json::to_value(result) else {
		unreachable!("a tool result serializes to a JSON object");
	};
	DetailedTask::new(task, TaskPayload::Completed { result })
}

/// An id the service does not know, or rejects as malformed, is no task: `-32602`.
fn task_error(error: &ServiceError, id: &str) -> ErrorData {
	unknown_id_error(error, || {
		ErrorData::invalid_params(format!("No task with id `{id}`."), None)
	})
}
