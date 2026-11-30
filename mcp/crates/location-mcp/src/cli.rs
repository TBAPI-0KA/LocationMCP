//! Command line: a required `--config`, then `serve` or `healthcheck`.

use std::{path::PathBuf, sync::Arc};

use anyhow::Context;
use clap::{CommandFactory, Parser, Subcommand, ValueEnum, error::ErrorKind};
use location_client::{
	http::{HttpClientConfig, HttpLocationService},
	service::LocationService,
};
use tokio::net::TcpListener;

use crate::{
	config::{Config, ServiceConfig},
	healthcheck, http, logging, shutdown, stdio, version,
};

#[derive(Debug, Parser)]
#[command(name = "location-mcp", about = "Location MCP server")]
pub struct Cli {
	/// TOML configuration file; required, there is no default.
	// clap cannot mark a global argument as required, so `parse_args` enforces it.
	#[arg(long, global = true, value_name = "PATH")]
	config: Option<PathBuf>,
	#[command(subcommand)]
	command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
	/// Run the MCP server.
	Serve {
		#[arg(long, value_enum)]
		transport: Transport,
	},
	/// Exit 0 when the HTTP transport answers `GET /health` at the configured address.
	Healthcheck,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Transport {
	Stdio,
	Http,
}

impl Cli {
	/// Parses the process arguments, exiting with a usage message on any mistake, a missing `--config` included.
	#[must_use]
	pub fn parse_args() -> Self {
		let cli = Self::parse();
		if cli.config.is_none() {
			Self::command()
				.error(
					ErrorKind::MissingRequiredArgument,
					"the following required argument was not provided: --config <PATH>",
				)
				.exit();
		}
		cli
	}

	/// Runs the chosen command.
	///
	/// # Errors
	/// When the configuration is unusable or the command fails.
	pub async fn run(self) -> anyhow::Result<()> {
		let path = self.config.as_deref().context("--config is required")?;
		let config = Config::load(path)?;
		match self.command {
			Command::Healthcheck => healthcheck::run(&config.http).await,
			Command::Serve { transport } => {
				logging::init(&config.log)?;
				let version = version::of_running_executable();
				let service = location_service(&config.service)?;
				let shutdown = shutdown::on_signal()?;
				match transport {
					Transport::Stdio => stdio::serve(&version, &service, shutdown).await,
					Transport::Http => {
						let listener = TcpListener::bind(config.http.bind)
							.await
							.with_context(|| format!("binding {}", config.http.bind))?;
						let router = http::router(&config.http, &version, &service, &shutdown);
						http::serve(listener, router, shutdown, &config.http).await
					}
				}
			}
		}
	}
}

/// The client of the location service. Building it opens no connection, so the server starts and
/// serves whether or not the service is up.
fn location_service(config: &ServiceConfig) -> anyhow::Result<Arc<dyn LocationService>> {
	let client = HttpLocationService::new(&HttpClientConfig {
		base_url: config.url.clone(),
		request_timeout: config.request_timeout(),
	})
	.context("building the location service client")?;
	Ok(Arc::new(client))
}
