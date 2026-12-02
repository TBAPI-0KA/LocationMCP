use std::time::Duration;

use location_client::{
	error::ServiceError,
	jobs::{JobResult, JobStatus},
	problems::{ABOUT_BLANK, JOB_FINISHED, ProblemDetails, VALIDATION_ERROR},
	service::MockLocationService,
};
use location_mcp_server::batch::task::{QUEUED, cancel, created, detailed, get, update};
use rmcp::model::{ErrorCode, TaskPayload, TaskStatus};
use serde_json::{Value, json};

use super::{JOB_ID, job, points};

const POLL: Duration = Duration::from_millis(1500);

fn problem(problem_type: &str, status: u16) -> ServiceError {
	ServiceError::Problem(ProblemDetails {
		problem_type: problem_type.to_owned(),
		title: "Problem".to_owned(),
		status,
		detail: None,
		errors: Vec::new(),
		job_status: None,
	})
}

#[test]
fn a_created_task_is_the_queued_job_without_a_time_to_live() {
	let job = job(JobStatus::Queued, 0, 1000);
	let value = serde_json::to_value(created(&job, POLL)).unwrap();
	assert_eq!(
		value,
		json!({
			"resultType": "task",
			"taskId": JOB_ID,
			"status": "working",
			"statusMessage": QUEUED,
			"createdAt": job.created_at,
			"lastUpdatedAt": job.updated_at,
			"ttlMs": null,
			"pollIntervalMs": 1500,
		})
	);
}

#[test]
fn a_queued_or_running_job_is_working_with_its_progress() {
	for status in [JobStatus::Queued, JobStatus::Running] {
		let task = detailed(&job(status, 250, 1000), None, POLL);
		assert_eq!(task.status(), TaskStatus::Working, "{status:?}");
		assert_eq!(task.payload, TaskPayload::Working);
		assert_eq!(
			task.task.status_message.as_deref(),
			Some("Converted 250 of 1000 points")
		);
		assert_eq!(task.task.task_id, JOB_ID);
		assert_eq!(task.task.ttl_ms, None);
		assert_eq!(task.task.poll_interval_ms, Some(1500));
	}
}

#[test]
fn a_completed_job_completes_the_task_with_the_tool_result() {
	let task = detailed(&job(JobStatus::Completed, 3, 3), Some(points(3)), POLL);
	assert_eq!(task.status(), TaskStatus::Completed);
	let TaskPayload::Completed { result } = &task.payload else {
		panic!("a completed task: {task:?}");
	};
	assert_eq!(result.get("isError"), Some(&json!(false)));
	assert_eq!(
		result["structuredContent"]["points"]
			.as_array()
			.map(Vec::len),
		Some(3)
	);
	let uris: Vec<&Value> = result["content"]
		.as_array()
		.expect("content")
		.iter()
		.filter_map(|block| block.get("uri"))
		.collect();
	assert_eq!(
		uris,
		[
			&json!(format!("location://jobs/{JOB_ID}/result")),
			&json!(format!("location://jobs/{JOB_ID}")),
		]
	);
}

#[test]
fn a_failed_job_completes_the_task_with_an_error_result() {
	let mut failed = job(JobStatus::Failed, 3, 10);
	failed.error = Some("interrupted".to_owned());
	let task = detailed(&failed, None, POLL);
	assert_eq!(task.status(), TaskStatus::Completed);
	let TaskPayload::Completed { result } = &task.payload else {
		panic!("a completed task: {task:?}");
	};
	assert_eq!(result.get("isError"), Some(&json!(true)));
	assert!(
		result["content"][0]["text"]
			.as_str()
			.is_some_and(|text| text.contains("interrupted")),
		"{result:?}"
	);
}

#[test]
fn a_cancelled_job_cancels_the_task() {
	let task = detailed(&job(JobStatus::Cancelled, 3, 10), None, POLL);
	assert_eq!(task.status(), TaskStatus::Cancelled);
	assert_eq!(task.payload, TaskPayload::Cancelled);
}

#[tokio::test]
async fn get_reads_the_job_and_the_points_of_a_small_completed_one() {
	let mut service = MockLocationService::new();
	service
		.expect_get_job()
		.withf(|id| id == JOB_ID)
		.returning(|_| Ok(job(JobStatus::Completed, 2, 2)));
	service
		.expect_job_result()
		.times(1)
		.returning(|_| Ok(JobResult { points: points(2) }));
	let result = get(&service, JOB_ID, POLL).await.expect("the task");
	assert_eq!(result.task.status(), TaskStatus::Completed);
}

#[tokio::test]
async fn an_id_that_is_no_jobs_is_invalid_params() {
	for error in [problem(ABOUT_BLANK, 404), problem(VALIDATION_ERROR, 400)] {
		let mut service = MockLocationService::new();
		let (get_error, cancel_error) = (error.clone(), error.clone());
		service
			.expect_get_job()
			.returning(move |_| Err(get_error.clone()));
		service
			.expect_cancel_job()
			.returning(move |_| Err(cancel_error.clone()));
		let get = get(&service, "nope", POLL).await.unwrap_err();
		let update = update(&service, "nope").await.unwrap_err();
		let cancel = cancel(&service, "nope").await.unwrap_err();
		for error in [get, update, cancel] {
			assert_eq!(error.code, ErrorCode::INVALID_PARAMS);
			assert!(error.message.contains("nope"), "{}", error.message);
		}
	}
}

#[tokio::test]
async fn an_unreachable_service_is_an_internal_error_with_a_fixed_text() {
	let mut service = MockLocationService::new();
	service
		.expect_get_job()
		.returning(|_| Err(ServiceError::Unavailable));
	service
		.expect_cancel_job()
		.returning(|_| Err(ServiceError::Timeout));
	let errors = [
		get(&service, JOB_ID, POLL).await.unwrap_err(),
		update(&service, JOB_ID).await.unwrap_err(),
		cancel(&service, JOB_ID).await.unwrap_err(),
	];
	for error in errors {
		assert_eq!(error.code, ErrorCode::INTERNAL_ERROR);
		assert!(!error.message.contains("http"), "{}", error.message);
	}
}

#[tokio::test]
async fn cancel_cancels_the_job_and_leaves_a_finished_one_as_it_is() {
	let mut service = MockLocationService::new();
	service
		.expect_cancel_job()
		.withf(|id| id == JOB_ID)
		.times(1)
		.returning(|_| Ok(job(JobStatus::Cancelled, 3, 10)));
	assert_eq!(cancel(&service, JOB_ID).await, Ok(()));

	let mut service = MockLocationService::new();
	service
		.expect_cancel_job()
		.times(1)
		.returning(|_| Err(problem(JOB_FINISHED, 409)));
	assert_eq!(cancel(&service, JOB_ID).await, Ok(()));
}

#[tokio::test]
async fn update_accepts_a_known_task_and_changes_nothing() {
	let mut service = MockLocationService::new();
	service
		.expect_get_job()
		.times(1)
		.returning(|_| Ok(job(JobStatus::Running, 3, 10)));
	assert_eq!(update(&service, JOB_ID).await, Ok(()));
}
