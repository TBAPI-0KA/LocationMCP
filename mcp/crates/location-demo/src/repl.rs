//! The interactive session: one command per line, until `quit` or the end of the input.

use crate::{
	commands::{self, Command},
	session::Session,
	terminal::{Input, Terminal},
};

/// The prompt of the session.
pub const PROMPT: &str = "location-demo> ";

/// Prints the banner, then reads lines from `terminal` and has `session` run their commands until
/// `quit`, the end of the input or Ctrl+C. A failed command leaves the session open.
pub async fn run(session: &Session, terminal: &dyn Terminal) {
	terminal.print(&session.banner());
	loop {
		let Input::Line(line) = terminal.read_line(PROMPT).await else {
			return;
		};
		match commands::parse_line(&line) {
			Ok(None) => {}
			Ok(Some(Command::Quit)) => return,
			Ok(Some(command)) => {
				session.run(&command).await;
			}
			Err(error) => terminal.print(&error.to_string()),
		}
	}
}
