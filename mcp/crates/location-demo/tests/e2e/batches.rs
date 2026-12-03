//! A batch conversion of `samples/capitals.csv`: a task on 2026-07-28, progress on 2025-11-25,
//! then its points read from the job's result.

use location_demo::connection::Connection;
use rmcp::model::ResourceContents;
use serde_json::{Value, json};

use crate::support::{Host, Output};

/// The points of `samples/capitals.csv`.
const POINTS: usize = 40;

targets!(scenario: stdio_2026_07_28, stdio_2025_11_25, http_2026_07_28, http_2025_11_25);

async fn scenario(host: &Host) {
	let mark = host.terminal.mark();
	let mut converted = None;
	if host.target.legacy() {
		host.until_printed(
			async || converted = Some(convert(host).await),
			|line| line.starts_with("progress "),
		)
		.await;
		progress_up_to_all_points(&host.terminal.since(mark));
	} else {
		converted = Some(convert(host).await);
	}
	let converted = converted.expect("a conversion");
	let job = job(&converted);
	if !host.target.legacy() {
		task_followed_to_completion(&converted, &job);
	}

	let uri = format!("location://jobs/{job}/result");
	let result = host
		.connection
		.read_resource(&uri)
		.await
		.expect("the result");
	let [ResourceContents::TextResourceContents { text, .. }] = result.contents.as_slice() else {
		panic!("one text content, not {:?}", result.contents);
	};
	let points: Value = serde_json::from_str(text).expect("the result as JSON");
	let points = points["points"].as_array().expect("the points");
	assert_eq!(points.len(), POINTS, "{text}");
}

/// Converts the sample, which succeeds with all its points.
async fn convert(host: &Host) -> Output {
	let converted = host
		.call(
			"convert_file",
			&json!({ "path": "samples/capitals.csv", "to": "ecef" }),
		)
		.await
		.succeeded();
	assert!(
		converted.contains(&format!(
			"Converted {POINTS} points from `llh` to `ecef`: job `"
		)),
		"{}",
		converted.text()
	);
	converted
}

/// The job's id, from the link to its result.
fn job(converted: &Output) -> String {
	converted
		.lines
		.iter()
		.find_map(|line| {
			line.strip_prefix("link: location://jobs/")?
				.split_once("/result ")
				.map(|(id, _)| id.to_owned())
		})
		.unwrap_or_else(|| panic!("no link to the result:\n{}", converted.text()))
}

/// Progress of at most every point, as `progress 25/40: Converted 25 of 40 points` prints it. The
/// client prints each notification from a task of its own, so the order is not checked.
fn progress_up_to_all_points(lines: &[String]) {
	for line in lines.iter().filter(|line| line.starts_with("progress ")) {
		let (done, rest) = line
			.strip_prefix("progress ")
			.and_then(|progress| progress.split_once('/'))
			.unwrap_or_else(|| panic!("{line}"));
		let done: usize = done.parse().unwrap_or_else(|_| panic!("{line}"));
		assert!((1..=POINTS).contains(&done), "{line}");
		assert_eq!(
			rest,
			format!("{POINTS}: Converted {done} of {POINTS} points")
		);
	}
}

/// The task's status messages, as `task <id>: working, Queued` prints them: queued, converting,
/// then completed.
fn task_followed_to_completion(converted: &Output, job: &str) {
	let prefix = format!("task {job}: ");
	let statuses: Vec<&str> = converted
		.lines
		.iter()
		.filter_map(|line| line.strip_prefix(&prefix))
		.collect();
	let [first, between @ .., last] = statuses.as_slice() else {
		panic!("no task followed:\n{}", converted.text());
	};
	assert_eq!(*first, "working, Queued", "{}", converted.text());
	assert_eq!(*last, "completed", "{}", converted.text());
	for status in between {
		let converting = status
			.strip_prefix("working, Converted ")
			.and_then(|status| status.strip_suffix(&format!(" of {POINTS} points")));
		assert!(converting.is_some(), "{status}");
	}
}
