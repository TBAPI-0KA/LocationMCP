mod result;
mod task;
mod watcher;

use location_client::{
	conversions::ConvertedPoint,
	coordinates::{EcefPoint, Frame},
	error::ServiceError,
	jobs::{Job, JobResult, JobStatus},
	problems::{JOB_FINISHED, ProblemDetails},
	service::MockLocationService,
};
use location_mcp_server::batch::{cancel_job, converted, inline_points, point_noun};

const JOB_ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91";

/// A job of `total` points, `processed` of them converted.
fn job(status: JobStatus, processed: u64, total: u64) -> Job {
	Job {
		id: JOB_ID.to_owned(),
		status,
		from: Frame::Llh,
		to: Frame::Ecef,
		origin: None,
		total,
		processed,
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:54.000Z".to_owned(),
		started_at: None,
		finished_at: None,
		error: None,
	}
}

fn points(count: usize) -> Vec<ConvertedPoint> {
	vec![
		ConvertedPoint::Ecef(EcefPoint {
			x: 6_378_137.0,
			y: 0.0,
			z: 0.0
		});
		count
	]
}

#[test]
fn progress_reads_as_converted_of_total() {
	assert_eq!(
		converted(&job(JobStatus::Running, 250, 1000)),
		"Converted 250 of 1000 points"
	);
}

#[test]
fn one_point_is_singular() {
	assert_eq!(
		converted(&job(JobStatus::Queued, 0, 1)),
		"Converted 0 of 1 point"
	);
	assert_eq!(point_noun(1_u64), "point");
	assert_eq!(point_noun(0_u64), "points");
	assert_eq!(point_noun(2_usize), "points");
}

#[tokio::test]
async fn a_finished_job_stays_as_it_is_and_cancelling_it_is_no_failure() {
	let mut service = MockLocationService::new();
	service
		.expect_cancel_job()
		.withf(|id| id == JOB_ID)
		.times(1)
		.returning(|_| {
			Err(ServiceError::Problem(ProblemDetails {
				problem_type: JOB_FINISHED.to_owned(),
				title: "Job finished".to_owned(),
				status: 409,
				detail: None,
				errors: Vec::new(),
				job_status: Some(JobStatus::Completed),
			}))
		});
	assert_eq!(cancel_job(&service, JOB_ID).await, Ok(()));
}

#[tokio::test]
async fn any_other_failure_to_cancel_is_the_services_error() {
	let mut service = MockLocationService::new();
	service
		.expect_cancel_job()
		.times(1)
		.returning(|_| Err(ServiceError::Unavailable));
	assert_eq!(
		cancel_job(&service, JOB_ID).await,
		Err(ServiceError::Unavailable)
	);
}

#[tokio::test]
async fn a_completed_job_of_at_most_100_points_brings_its_points() {
	let mut service = MockLocationService::new();
	service
		.expect_job_result()
		.withf(|id| id == JOB_ID)
		.times(1)
		.returning(|_| {
			Ok(JobResult {
				points: points(100),
			})
		});
	let read = inline_points(&service, &job(JobStatus::Completed, 100, 100)).await;
	assert_eq!(read, Ok(Some(points(100))));
}

#[tokio::test]
async fn a_larger_or_unfinished_job_brings_no_points_and_reads_nothing() {
	// The mock has no expectations: a read would fail the test.
	let service = MockLocationService::new();
	for job in [
		job(JobStatus::Completed, 101, 101),
		job(JobStatus::Running, 10, 40),
		job(JobStatus::Failed, 10, 40),
		job(JobStatus::Cancelled, 10, 40),
	] {
		assert_eq!(inline_points(&service, &job).await, Ok(None), "{job:?}");
	}
}

#[tokio::test]
async fn a_failed_read_of_the_points_is_the_services_error() {
	let mut service = MockLocationService::new();
	service
		.expect_job_result()
		.returning(|_| Err(ServiceError::Unavailable));
	let read = inline_points(&service, &job(JobStatus::Completed, 3, 3)).await;
	assert_eq!(read, Err(ServiceError::Unavailable));
}
