//! The terminal: reading a line, and printing, also while a line is being read.

use std::{
	io::{self, Write},
	sync::{Mutex, PoisonError, mpsc},
	thread,
};

use async_trait::async_trait;
use rustyline::{Config, DefaultEditor, ExternalPrinter, error::ReadlineError};
use tokio::sync::oneshot;

/// What reading a line gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
	/// The line, without its line break.
	Line(String),
	/// Ctrl+C.
	Interrupted,
	/// The end of the input, Ctrl+D, or an input that cannot be read.
	End,
}

/// Where the host reads its commands and answers, and prints its output.
#[cfg_attr(feature = "mocks", mockall::automock)]
#[async_trait]
pub trait Terminal: Send + Sync {
	/// Reads one line after `prompt`, which a terminal shows and a pipe does not.
	async fn read_line(&self, prompt: &str) -> Input;

	/// Prints `text` and a line break; while a line is being read, above it.
	fn print(&self, text: &str);
}

/// The terminal over rustyline. The editor runs on a thread of its own, which reads a line for
/// each request of [`Terminal::read_line`]. When the input or the output is not a terminal,
/// rustyline reads plain lines and printing goes straight to standard output.
pub struct LineEditor {
	requests: mpsc::Sender<LineRequest>,
	/// rustyline's printer, which prints above the line being read and redraws it; `None` when
	/// either end is not a terminal.
	printer: Mutex<Option<Box<dyn ExternalPrinter + Send>>>,
}

struct LineRequest {
	prompt: String,
	reply: oneshot::Sender<Input>,
}

impl LineEditor {
	/// Opens the editor on the process's standard input and output and starts its thread.
	///
	/// # Errors
	/// When rustyline cannot open the terminal, or the thread cannot start.
	pub fn start() -> Result<Self, ReadlineError> {
		let mut editor =
			DefaultEditor::with_config(Config::builder().auto_add_history(true).build())?;
		let printer = editor
			.create_external_printer()
			.ok()
			.map(|printer| Box::new(printer) as Box<dyn ExternalPrinter + Send>);
		let (requests, received) = mpsc::channel::<LineRequest>();
		thread::Builder::new()
			.name("line-editor".to_owned())
			.spawn(move || {
				for request in received {
					let input = match editor.readline(&request.prompt) {
						Ok(line) => Input::Line(line),
						Err(ReadlineError::Interrupted) => Input::Interrupted,
						Err(_) => Input::End,
					};
					// The reader may have stopped waiting.
					let _ = request.reply.send(input);
				}
			})?;
		Ok(Self {
			requests,
			printer: Mutex::new(printer),
		})
	}
}

#[async_trait]
impl Terminal for LineEditor {
	async fn read_line(&self, prompt: &str) -> Input {
		let (reply, input) = oneshot::channel();
		let request = LineRequest {
			prompt: prompt.to_owned(),
			reply,
		};
		if self.requests.send(request).is_err() {
			return Input::End;
		}
		input.await.unwrap_or(Input::End)
	}

	fn print(&self, text: &str) {
		let mut printer = self.printer.lock().unwrap_or_else(PoisonError::into_inner);
		// Output that cannot be written has nowhere to report its failure.
		if let Some(printer) = printer.as_mut() {
			let _ = printer.print(format!("{text}\n"));
		} else {
			let mut stdout = io::stdout().lock();
			let _ = writeln!(stdout, "{text}").and_then(|()| stdout.flush());
		}
	}
}
