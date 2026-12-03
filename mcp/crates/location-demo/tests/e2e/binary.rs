//! The packaged demo host over stdio, from the repository root: one command, and an interactive
//! session fed through a pipe.

use std::{env::consts::EXE_SUFFIX, fmt, process::Stdio};

use serde_json::Value;
use tokio::{io::AsyncWriteExt, process::Command};

use crate::support::{TOOLS, Target, assert_near, is_notification, repository, within};

const AREA: &str = r#"{"vertices":[{"latitude":0,"longitude":0},{"latitude":0,"longitude":1},{"latitude":1,"longitude":0}]}"#;

const BEYOND_THE_POLE: &str =
	r#"{"from":{"latitude":91,"longitude":2.2945},"to":{"latitude":51.5007,"longitude":-0.1246}}"#;

targets!(scenario(Target): stdio_2026_07_28, stdio_2025_11_25);

async fn scenario(target: Target) {
	let measured = demo(target, &["call", "measure_area", AREA], None).await;
	assert_eq!(measured.status, Some(0), "{measured}");
	measured.assert_area();

	let refused = demo(target, &["call", "measure_distance", BEYOND_THE_POLE], None).await;
	assert_eq!(refused.status, Some(1), "{refused}");
	assert!(
		refused
			.own()
			.first()
			.is_some_and(|line| line.starts_with("Error: from.latitude: ")),
		"{refused}"
	);

	let input = format!("tools\ncall measure_area {AREA}\nquit\n");
	let session = demo(target, &[], Some(&input)).await;
	assert_eq!(session.status, Some(0), "{session}");
	let own = session.own();
	assert!(
		own.first()
			.is_some_and(|line| line.starts_with("location-mcp ")),
		"{session}"
	);
	for tool in TOOLS {
		assert!(
			own.iter()
				.any(|line| line.split_whitespace().next() == Some(tool)),
			"{tool} is not listed: {session}"
		);
	}
	session.assert_area();
}

/// What a run of the demo host printed, and its exit status.
struct Run {
	status: Option<i32>,
	stdout: String,
	stderr: String,
}

impl Run {
	/// The lines of standard output, without the notifications printed meanwhile.
	fn own(&self) -> Vec<&str> {
		self.stdout
			.lines()
			.filter(|line| !is_notification(line))
			.collect()
	}

	/// Fails the test unless a line holds the area of [`AREA`].
	fn assert_area(&self) {
		let area = self
			.stdout
			.lines()
			.find_map(|line| {
				serde_json::from_str::<Value>(line)
					.ok()
					.filter(|area| area.get("area").is_some())
			})
			.unwrap_or_else(|| panic!("no area in:\n{self}"));
		assert_near(&area["area"], 6_154_854_786.721, 1e-2);
	}
}

impl fmt::Display for Run {
	fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(
			formatter,
			"status {:?}\nstdout:\n{}\nstderr:\n{}",
			self.status, self.stdout, self.stderr
		)
	}
}

/// Runs `deploy/location-demo` over stdio on `target`'s revision with `arguments` after the
/// options, from the repository root; `input` is piped to it, or it reads nothing.
async fn demo(target: Target, arguments: &[&str], input: Option<&str>) -> Run {
	let repository = repository();
	let mut child = Command::new(repository.join(format!("deploy/location-demo{EXE_SUFFIX}")))
		.args([
			"--config",
			"deploy/location-demo.local.toml",
			"--transport",
			"stdio",
		])
		.args(["--protocol", target.revision()])
		.args(arguments)
		.current_dir(&repository)
		.stdin(if input.is_some() {
			Stdio::piped()
		} else {
			Stdio::null()
		})
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.kill_on_drop(true)
		.spawn()
		.expect("the packaged demo host starts");
	if let Some(input) = input {
		let mut stdin = child.stdin.take().expect("the demo host's input");
		stdin
			.write_all(input.as_bytes())
			.await
			.expect("the session's commands");
	}
	let output = within("the packaged demo host", child.wait_with_output())
		.await
		.expect("the demo host's output");
	Run {
		status: output.status.code(),
		stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
		stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
	}
}
