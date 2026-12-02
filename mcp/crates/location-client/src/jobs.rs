//! Batch conversion jobs.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
	conversions::ConvertedPoint,
	coordinates::{Frame, LlhPoint},
};

/// Where a job stands; `completed`, `failed` and `cancelled` are final.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum JobStatus {
	Queued,
	Running,
	Completed,
	Failed,
	Cancelled,
}

/// A batch conversion job: its status and progress, without its points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Job {
	/// A UUID, version 7.
	pub id: String,
	pub status: JobStatus,
	pub from: Frame,
	pub to: Frame,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub origin: Option<LlhPoint>,
	/// Points in the batch.
	pub total: u64,
	/// Points converted so far.
	pub processed: u64,
	/// ISO 8601 UTC with milliseconds, like every timestamp of a job.
	pub created_at: String,
	pub updated_at: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub started_at: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub finished_at: Option<String>,
	/// Why a failed job failed.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub error: Option<String>,
}

/// The converted points of a completed job, in input order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobResult {
	pub points: Vec<ConvertedPoint>,
}
