//! `location-mcp` binary: `serve --transport stdio|http` and `healthcheck`.

use std::process::ExitCode;

use location_mcp::cli::Cli;

fn main() -> ExitCode {
	let cli = Cli::parse_args();
	let runtime = match tokio::runtime::Runtime::new() {
		Ok(runtime) => runtime,
		Err(error) => {
			eprintln!("error: starting the async runtime: {error}");
			return ExitCode::FAILURE;
		}
	};
	let result = runtime.block_on(cli.run());
	// A blocking read of stdin cannot be interrupted, and waiting for it would hang the exit.
	runtime.shutdown_background();
	match result {
		Ok(()) => ExitCode::SUCCESS,
		Err(error) => {
			eprintln!("error: {error:#}");
			ExitCode::FAILURE
		}
	}
}
