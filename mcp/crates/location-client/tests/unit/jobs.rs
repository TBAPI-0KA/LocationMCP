use location_client::{
	conversions::ConvertedPoint,
	coordinates::{EcefPoint, Frame},
	jobs::{Job, JobResult, JobStatus},
};
use serde_json::json;

#[test]
fn a_running_job_reads_without_its_absent_members() {
	let job: Job = serde_json::from_value(json!({
		"id": "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90",
		"status": "running",
		"from": "llh",
		"to": "ecef",
		"total": 100,
		"processed": 40,
		"createdAt": "2026-03-14T09:26:53.589Z",
		"updatedAt": "2026-03-14T09:26:54.000Z",
		"startedAt": "2026-03-14T09:26:53.600Z",
	}))
	.unwrap();
	assert_eq!(job.status, JobStatus::Running);
	assert_eq!((job.from, job.to), (Frame::Llh, Frame::Ecef));
	assert_eq!((job.processed, job.total), (40, 100));
	assert_eq!(job.origin, None);
	assert_eq!(job.started_at.as_deref(), Some("2026-03-14T09:26:53.600Z"));
	assert_eq!(job.finished_at, None);
	assert_eq!(job.error, None);
}

#[test]
fn a_failed_job_reads_its_error() {
	let job: Job = serde_json::from_value(json!({
		"id": "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90",
		"status": "failed",
		"from": "enu",
		"to": "llh",
		"origin": { "latitude": 48.8584, "longitude": 2.2945, "height": 0.0 },
		"total": 3,
		"processed": 1,
		"createdAt": "2026-03-14T09:26:53.589Z",
		"updatedAt": "2026-03-14T09:26:54.000Z",
		"finishedAt": "2026-03-14T09:26:54.000Z",
		"error": "interrupted",
	}))
	.unwrap();
	assert_eq!(job.status, JobStatus::Failed);
	assert_eq!(job.error.as_deref(), Some("interrupted"));
	assert!(job.origin.is_some());
}

#[test]
fn a_result_reads_its_points_in_order() {
	let result: JobResult = serde_json::from_value(json!({
		"points": [{ "x": 1.0, "y": 2.0, "z": 3.0 }, { "x": 4.0, "y": 5.0, "z": 6.0 }],
	}))
	.unwrap();
	assert_eq!(
		result.points,
		[
			ConvertedPoint::Ecef(EcefPoint {
				x: 1.0,
				y: 2.0,
				z: 3.0
			}),
			ConvertedPoint::Ecef(EcefPoint {
				x: 4.0,
				y: 5.0,
				z: 6.0
			}),
		]
	);
}

#[test]
fn statuses_are_named_in_lowercase() {
	let statuses = serde_json::to_value([
		JobStatus::Queued,
		JobStatus::Running,
		JobStatus::Completed,
		JobStatus::Failed,
		JobStatus::Cancelled,
	])
	.unwrap();
	assert_eq!(
		statuses,
		json!(["queued", "running", "completed", "failed", "cancelled"])
	);
}

#[test]
fn a_job_schema_names_the_members_every_job_writes() {
	let schema = crate::output_schema::<Job>();
	assert_eq!(
		schema["required"],
		json!([
			"id",
			"status",
			"from",
			"to",
			"total",
			"processed",
			"createdAt",
			"updatedAt",
		])
	);
	for optional in ["origin", "startedAt", "finishedAt", "error"] {
		assert!(
			schema["properties"][optional].is_object(),
			"{optional}: {schema}"
		);
	}
}
