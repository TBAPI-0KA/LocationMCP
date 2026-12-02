//! Command line: a required `--config`, then `serve` or `healthcheck`.

use std::{path::PathBuf, sync::Arc};

use anyhow::Context;
use clap::{CommandFactory, Parser, Subcommand, ValueEnum, error::ErrorKind};
use location_client::{
	feed::{EventFeed, EventFollower},
	http::{HttpClientConfig, HttpEventConnector, HttpLocationService},
	service::LocationService,
};
use location_mcp_server::{
	LocationMcpServer,
	batch::{Batches, watcher::FeedJobWatcher},
	elicitation::state::{RequestStates, STATE_TTL},
	files::fs::FsFileAccess,
	subscriptions::{SubscriptionHub, hub::InMemorySubscriptionHub, relay::EventRelay},
};
use rmcp::model::RequestStateCodec;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use crate::{
	config::{Config, RequestStateConfig, ServiceConfig},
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
				let feed = event_feed(&config.service, &shutdown)?;
				let subscriptions = subscription_hub(feed.as_ref());
				let batches = batches(&config, &service, &feed)?;
				let states = request_states(config.request_state.as_ref())?;
				let handler =
					LocationMcpServer::new(&version, &service, &subscriptions, &batches, &states);
				match transport {
					Transport::Stdio => stdio::serve(&version, handler, shutdown).await,
					Transport::Http => {
						let listener = TcpListener::bind(config.http.bind)
							.await
							.with_context(|| format!("binding {}", config.http.bind))?;
						let router = http::router(&config.http, &version, handler, &shutdown);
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

/// The one follower of the service's event stream, which runs until `shutdown`. Like the client, it
/// opens no connection at startup: it connects in the background and retries while the service is
/// down.
fn event_feed(
	config: &ServiceConfig,
	shutdown: &CancellationToken,
) -> anyhow::Result<Arc<dyn EventFeed>> {
	let connector =
		HttpEventConnector::new(&config.url).context("building the event stream client")?;
	Ok(Arc::new(EventFollower::spawn(
		Arc::new(connector),
		shutdown.clone(),
	)))
}

/// The hub of change notifications every handler shares, fed by `feed`.
fn subscription_hub(feed: &dyn EventFeed) -> Arc<dyn SubscriptionHub> {
	let hub: Arc<dyn SubscriptionHub> = Arc::new(InMemorySubscriptionHub::default());
	EventRelay::new(Arc::clone(&hub)).spawn(feed);
	hub
}

/// The sealing of the questions' `requestState`, with the configured key, or else with 32 random
/// bytes: a key of this process alone, so its states open nowhere else.
fn request_states(config: Option<&RequestStateConfig>) -> anyhow::Result<RequestStates> {
	let key = if let Some(config) = config {
		config.key_bytes().map_err(anyhow::Error::msg)?
	} else {
		let mut key = vec![0; RequestStateCodec::MIN_KEY_LENGTH];
		getrandom::fill(&mut key)
			.map_err(|error| anyhow::anyhow!("generating the request state key: {error}"))?;
		key
	};
	let codec = RequestStateCodec::try_new(key).context("building the request state codec")?;
	Ok(RequestStates::new(codec, STATE_TTL))
}

/// What the batch tools need besides the service: the allowed directories with their limits, and
/// a watcher that follows a job through `feed`.
fn batches(
	config: &Config,
	service: &Arc<dyn LocationService>,
	feed: &Arc<dyn EventFeed>,
) -> anyhow::Result<Batches> {
	let poll_interval = config.tasks.poll_interval();
	Ok(Batches {
		files: Arc::new(
			FsFileAccess::new(
				config.files.roots.clone(),
				config.files.max_bytes,
				config.files.max_points,
			)
			.context("resolving the working directory")?,
		),
		watcher: Arc::new(FeedJobWatcher::new(
			Arc::clone(service),
			Arc::clone(feed),
			poll_interval,
		)),
		poll_interval,
	})
}
