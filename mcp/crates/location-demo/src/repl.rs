//! The interactive session: one command per line, until `quit` or the end of the input.

use crate::{
	cancellation::Cancellation,
	commands::{self, Command},
	session::Session,
	terminal::{Input, Terminal},
};

/// The prompt of the session.
pub const PROMPT: &str = "location-demo> ";

/// Prints the banner and opens the session's listen stream, then reads lines from `terminal` and
/// has `session` run their commands until `quit` or the end of the input. Ctrl+C at the prompt
/// discards the line, and while a command runs it cancels the command. A failed or cancelled
/// command leaves the session open.
pub async fn run(session: &Session, terminal: &dyn Terminal) {
	terminal.print(&session.banner());
	session.subscriptions().listen().await;
	loop {
		let line = match terminal.read_line(PROMPT).await {
			Input::Line(line) => line,
			Input::Interrupted => continue,
			Input::End => break,
		};
		match commands::parse_line(&line) {
			Ok(None) => {}
			Ok(Some(Command::Quit)) => break,
			Ok(Some(command)) => {
				let cancellation = Cancellation::new();
				cancellation
					.on_ctrl_c(session.run(&command, &cancellation))
					.await;
			}
			Err(error) => terminal.print(&error.to_string()),
		}
	}
	session.subscriptions().close().await;
}
