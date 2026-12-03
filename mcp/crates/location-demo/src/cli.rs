//! Command line: a required `--config` and `--transport`, the protocol revision, and the command
//! to run once, if any.

use std::path::PathBuf;

use clap::Parser;

use crate::{client::Era, connection::Transport};

#[derive(Debug, Parser)]
#[command(name = "location-demo", about = "Terminal MCP host for Location MCP")]
pub struct Cli {
	/// TOML configuration file; required, there is no default.
	#[arg(long, value_name = "PATH")]
	pub config: PathBuf,
	/// Start the configured server over stdio, or connect to the configured URL.
	#[arg(long, value_enum)]
	pub transport: Transport,
	/// The protocol revision to connect with.
	#[arg(long, value_enum, default_value_t = Era::Modern)]
	pub protocol: Era,
	/// A command to run once, with its arguments; without one, the interactive session opens.
	#[arg(
		trailing_var_arg = true,
		allow_hyphen_values = true,
		value_name = "COMMAND"
	)]
	pub command: Vec<String>,
}
