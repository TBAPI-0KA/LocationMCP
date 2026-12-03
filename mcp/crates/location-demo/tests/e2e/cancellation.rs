//! A batch conversion of `samples/grid-1000.csv` cancelled once it shows its first status: the task
//! ends `cancelled` on 2026-07-28, and on 2025-11-25 the server's log says the job went with its
//! call.

use location_demo::{
	cancellation::Cancellation,
	commands,
	session::{CANCELLED, Outcome},
};

use crate::support::{Host, within};

const CONVERSION: &str = r#"call convert_file {"path":"samples/grid-1000.csv","to":"ecef"}"#;

targets!(scenario: stdio_2026_07_28, stdio_2025_11_25, http_2026_07_28, http_2025_11_25);

async fn scenario(host: &Host) {
	let legacy = host.target.legacy();
	if legacy {
		host.run("level info").await.succeeded();
	}
	let command = commands::parse_line(CONVERSION)
		.expect("a valid command")
		.expect("a command");
	let cancellation = Cancellation::new();
	let mark = host.terminal.mark();
	// The first task status on 2026-07-28, the first progress notification on 2025-11-25.
	let first = if legacy { "progress " } else { "task " };
	let (outcome, ()) = within("the cancelled conversion", async {
		tokio::join!(host.session.run(&command, &cancellation), async {
			host.terminal
				.printed(mark, |line| line.starts_with(first))
				.await;
			cancellation.trigger();
		})
	})
	.await;
	let printed = host.terminal.since(mark).join("\n");
	assert_eq!(outcome, Outcome::Cancelled, "{printed}");
	if legacy {
		assert!(printed.lines().any(|line| line == CANCELLED), "{printed}");
		host.terminal
			.expect_line(mark, "the log message of the cancelled job", |line| {
				line.starts_with(
					"log info location-mcp: \"The batch job of 1000 points was cancelled with its call after ",
				)
			})
			.await;
	} else {
		let task = printed
			.lines()
			.find_map(|line| line.strip_prefix("task ")?.split_once(':'))
			.map(|(id, _)| id)
			.expect("a task");
		let cancelled = format!("task {task}: cancelled");
		assert!(printed.lines().any(|line| line == cancelled), "{printed}");
	}
}
