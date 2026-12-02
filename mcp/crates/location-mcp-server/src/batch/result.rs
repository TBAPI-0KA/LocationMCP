//! The tool result of a finished batch job, the same whether a call or a task delivers it.

use location_client::{conversions::ConvertedPoint, jobs::Job};
use rmcp::model::{CallToolResult, ContentBlock};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

use super::point_noun;
use crate::resources::{job_link, job_result_link};

/// The most points a result carries itself. A larger result stays in the service and is read
/// through `location://jobs/{id}/result`, which keeps the call result small.
pub const INLINE_POINTS: u64 = 100;

/// The structured content of a completed batch: the job and, for at most [`INLINE_POINTS`] points,
/// the converted points.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct BatchOutput {
	/// The job: its id, status, frames and progress.
	pub job: Job,
	/// The converted points in input order, in the members of the frame `to`; absent when the job has more than 100 points.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub points: Option<Vec<ConvertedPoint>>,
}

/// The result of a completed job: the job and its `points` as structured content, a summary, and
/// links to the job's result and to the job.
#[must_use]
pub fn completed(job: &Job, points: Option<Vec<ConvertedPoint>>) -> CallToolResult {
	let result_link = job_result_link(job);
	let summary = format!(
		"Converted {} {} from `{}` to `{}`: job `{}` completed. The points are at `{}`.",
		job.total,
		point_noun(job.total),
		job.from,
		job.to,
		job.id,
		result_link.uri
	);
	let output = BatchOutput {
		job: job.clone(),
		points,
	};
	let mut result = CallToolResult::success(vec![
		ContentBlock::text(summary),
		ContentBlock::resource_link(result_link),
		ContentBlock::resource_link(job_link(job)),
	]);
	result.structured_content = Some(to_json(&output));
	result
}

/// The `isError` result of a failed job: its error, and a link to the job.
#[must_use]
pub fn failed(job: &Job) -> CallToolResult {
	let reason = job.error.as_deref().unwrap_or("no reason given");
	unfinished(job, format!("Job `{}` failed: {reason}.", job.id))
}

/// The `isError` result of a job cancelled before it completed, with a link to the job.
#[must_use]
pub fn cancelled(job: &Job) -> CallToolResult {
	unfinished(
		job,
		format!(
			"Job `{}` was cancelled after {} of {} {}.",
			job.id,
			job.processed,
			job.total,
			point_noun(job.total)
		),
	)
}

fn unfinished(job: &Job, text: String) -> CallToolResult {
	CallToolResult::error(vec![
		ContentBlock::text(text),
		ContentBlock::resource_link(job_link(job)),
	])
}

/// Plain data always serializes.
fn to_json(output: &BatchOutput) -> Value {
	serde_json::to_value(output).expect("a job and its points serialize to JSON")
}
