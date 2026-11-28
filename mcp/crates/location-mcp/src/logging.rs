//! Tracing to stderr: stdout belongs to the stdio transport. The filter comes from the
//! configuration file, never from `RUST_LOG`.

use std::io::{IsTerminal, stderr};

use anyhow::Context;
use tracing_subscriber::EnvFilter;

use crate::config::{LogConfig, LogFormat};

/// Installs the global subscriber.
///
/// # Errors
/// When `log.filter` is not a valid directive or a subscriber is already installed.
pub fn init(config: &LogConfig) -> anyhow::Result<()> {
	let filter = EnvFilter::try_new(&config.filter)
		.with_context(|| format!("invalid configuration: `log.filter` = {:?}", config.filter))?;
	let builder = tracing_subscriber::fmt()
		.with_writer(stderr)
		.with_env_filter(filter);
	let installed = match config.format {
		LogFormat::Text => builder.with_ansi(stderr().is_terminal()).try_init(),
		LogFormat::Json => builder.json().try_init(),
	};
	installed.map_err(|error| anyhow::anyhow!("installing the log subscriber: {error}"))
}
