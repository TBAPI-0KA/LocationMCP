//! `location-demo` binary: the composition root. It runs the command given after the options, or
//! the interactive session.

use std::{process::ExitCode, sync::Arc};

use clap::Parser;
use location_demo::{
	cancellation::Cancellation,
	cli::Cli,
	client::DemoClient,
	commands,
	config::Config,
	connection::{RmcpConnection, Target, Transport},
	questions::{TerminalUser, User},
	repl,
	session::{Outcome, Session},
	terminal::{LineEditor, Terminal},
};

fn main() -> ExitCode {
	let cli = Cli::parse();
	let runtime = match tokio::runtime::Runtime::new() {
		Ok(runtime) => runtime,
		Err(error) => {
			eprintln!("error: starting the async runtime: {error}");
			return ExitCode::FAILURE;
		}
	};
	let result = runtime.block_on(run(cli));
	runtime.shutdown_background();
	match result {
		Ok(Outcome::Succeeded) => ExitCode::SUCCESS,
		Ok(Outcome::Failed) => ExitCode::FAILURE,
		// The status of a shell's command interrupted with Ctrl+C.
		Ok(Outcome::Cancelled) => ExitCode::from(130),
		Err(error) => {
			eprintln!("error: {error}");
			ExitCode::FAILURE
		}
	}
}

/// Connects, runs the one command or the interactive session, and closes the connection.
async fn run(cli: Cli) -> Result<Outcome, String> {
	let config = Config::load(&cli.config).map_err(|error| error.to_string())?;
	let terminal: Arc<dyn Terminal> =
		Arc::new(LineEditor::start().map_err(|error| format!("opening the terminal: {error}"))?);
	let user: Arc<dyn User> = Arc::new(TerminalUser::new(Arc::clone(&terminal)));
	let client = DemoClient::new(
		cli.protocol,
		Arc::clone(&user),
		Arc::clone(&terminal),
		&config.roots.directories,
	);
	let target = match cli.transport {
		// The server starts where the host was started, as a host like Claude Code starts it.
		Transport::Stdio => Target::Stdio {
			binary: config.stdio.binary,
			config: config.stdio.config,
			working_directory: std::env::current_dir()
				.map_err(|error| format!("reading the working directory: {error}"))?,
		},
		Transport::Http => Target::Http {
			url: config.http.url,
		},
	};
	let connection = match RmcpConnection::connect(&target, client, Arc::clone(&terminal)).await {
		Ok(connection) => Arc::new(connection),
		Err(error) => {
			let mut message = error.reason;
			if !error.server_output.is_empty() {
				message.push_str("\nThe server's last lines:");
				for line in error.server_output {
					message.push('\n');
					message.push_str(&line);
				}
			}
			return Err(message);
		}
	};
	let session = Session::new(connection.clone(), user, Arc::clone(&terminal));
	let outcome = if cli.command.is_empty() {
		repl::run(&session, terminal.as_ref()).await;
		Outcome::Succeeded
	} else {
		match commands::parse_words(&cli.command) {
			Ok(command) => {
				let cancellation = Cancellation::new();
				cancellation
					.on_ctrl_c(session.run_once(&command, &cancellation))
					.await
			}
			Err(error) => {
				terminal.print(&error.to_string());
				Outcome::Failed
			}
		}
	};
	connection.close().await;
	Ok(outcome)
}
