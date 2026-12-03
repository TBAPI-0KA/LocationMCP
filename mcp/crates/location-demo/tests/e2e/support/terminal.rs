//! A terminal that records what the host prints.

use async_trait::async_trait;
use location_demo::terminal::{Input, Terminal};
use tokio::sync::watch;

use super::DEADLINE;

/// A terminal that reads nothing and records every printed line, so that a test can await one.
#[derive(Default)]
pub struct RecordingTerminal {
	lines: watch::Sender<Vec<String>>,
}

impl RecordingTerminal {
	/// The number of lines printed so far, which marks where later lines start.
	pub fn mark(&self) -> usize {
		self.lines.borrow().len()
	}

	/// The lines printed after `mark`.
	pub fn since(&self, mark: usize) -> Vec<String> {
		self.lines.borrow()[mark..].to_vec()
	}

	/// The first line printed after `mark` that `matches`, once there is one.
	pub async fn printed(&self, mark: usize, matches: impl Fn(&str) -> bool) -> String {
		let mut lines = self.lines.subscribe();
		let found = lines
			.wait_for(|lines| lines[mark..].iter().any(|line| matches(line)))
			.await
			.expect("the terminal outlives its receivers");
		found[mark..]
			.iter()
			.find(|line| matches(line))
			.cloned()
			.expect("a line that matches")
	}

	/// [`Self::printed`], within the deadline; `what` names the line in the failure, with the lines
	/// printed after `mark`.
	pub async fn expect_line(
		&self,
		mark: usize,
		what: &str,
		matches: impl Fn(&str) -> bool,
	) -> String {
		tokio::time::timeout(DEADLINE, self.printed(mark, matches))
			.await
			.unwrap_or_else(|_| {
				panic!(
					"no {what} within {DEADLINE:?}, among:\n{}",
					self.since(mark).join("\n")
				)
			})
	}
}

#[async_trait]
impl Terminal for RecordingTerminal {
	async fn read_line(&self, _prompt: &str) -> Input {
		Input::End
	}

	fn print(&self, text: &str) {
		self.lines
			.send_modify(|lines| lines.extend(text.lines().map(str::to_owned)));
	}
}
