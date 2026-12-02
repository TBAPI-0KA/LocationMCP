use location_client::jobs::JobStatus;
use location_mcp_server::batch::result::{cancelled, completed, failed};
use rmcp::model::{CallToolResult, Resource};
use serde_json::json;

use super::{JOB_ID, job, points};

fn text(result: &CallToolResult) -> &str {
	&result.content[0].as_text().expect("a text first").text
}

fn links(result: &CallToolResult) -> Vec<&Resource> {
	result.content[1..]
		.iter()
		.map(|block| block.as_resource_link().expect("a resource link"))
		.collect()
}

#[test]
fn a_small_job_carries_the_job_and_its_points_with_two_links_and_a_summary() {
	let job = job(JobStatus::Completed, 40, 40);
	let result = completed(&job, Some(points(40)));
	assert_eq!(result.is_error, Some(false));
	let structured = result
		.structured_content
		.clone()
		.expect("structured content");
	assert_eq!(structured["job"], serde_json::to_value(&job).unwrap());
	assert_eq!(structured["points"].as_array().map(Vec::len), Some(40));
	assert_eq!(
		structured["points"][0],
		json!({ "x": 6_378_137.0, "y": 0.0, "z": 0.0 })
	);
	let summary = text(&result);
	for part in ["40 points", "`llh`", "`ecef`", JOB_ID] {
		assert!(summary.contains(part), "{summary}");
	}
	let links = links(&result);
	let uris: Vec<&str> = links.iter().map(|link| link.uri.as_str()).collect();
	assert_eq!(
		uris,
		[
			format!("location://jobs/{JOB_ID}/result"),
			format!("location://jobs/{JOB_ID}"),
		]
	);
	assert!(
		links
			.iter()
			.all(|link| link.mime_type.as_deref() == Some("application/json"))
	);
}

#[test]
fn a_large_job_carries_the_job_without_points() {
	let job = job(JobStatus::Completed, 1000, 1000);
	let result = completed(&job, None);
	let structured = result
		.structured_content
		.clone()
		.expect("structured content");
	assert_eq!(
		structured,
		json!({ "job": serde_json::to_value(&job).unwrap() })
	);
	assert!(text(&result).contains(&format!("location://jobs/{JOB_ID}/result")));
	assert_eq!(links(&result).len(), 2);
}

#[test]
fn a_failed_job_is_an_error_with_its_reason_and_a_link_to_the_job() {
	let mut job = job(JobStatus::Failed, 3, 10);
	job.error = Some("interrupted".to_owned());
	let result = failed(&job);
	assert_eq!(result.is_error, Some(true));
	assert_eq!(result.structured_content, None);
	assert_eq!(
		text(&result),
		format!("Job `{JOB_ID}` failed: interrupted.")
	);
	let links = links(&result);
	assert_eq!(links.len(), 1);
	assert_eq!(links[0].uri, format!("location://jobs/{JOB_ID}"));
}

#[test]
fn a_cancelled_job_is_an_error_saying_so() {
	let result = cancelled(&job(JobStatus::Cancelled, 3, 10));
	assert_eq!(result.is_error, Some(true));
	assert!(text(&result).contains("cancelled"), "{}", text(&result));
	assert_eq!(links(&result).len(), 1);
}

#[test]
fn a_job_of_one_point_says_point() {
	let done = completed(&job(JobStatus::Completed, 1, 1), Some(points(1)));
	assert!(
		text(&done).starts_with("Converted 1 point from `llh` to `ecef`"),
		"{}",
		text(&done)
	);
	let stopped = cancelled(&job(JobStatus::Cancelled, 0, 1));
	assert!(
		text(&stopped).ends_with("was cancelled after 0 of 1 point."),
		"{}",
		text(&stopped)
	);
	for link in links(&done) {
		let description = link.description.as_deref().unwrap_or_default();
		assert!(!description.contains("1 points"), "{description}");
		assert!(!description.contains("1 converted points"), "{description}");
	}
}
