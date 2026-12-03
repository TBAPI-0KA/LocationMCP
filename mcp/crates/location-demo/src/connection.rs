//! The requests the host sends, and the rmcp connection that carries them.

// rmcp marks logging and `resources/subscribe` deprecated; both are sent on 2025-11-25 only.
#![allow(deprecated)]

use std::{
	collections::VecDeque,
	fmt,
	path::PathBuf,
	process::Stdio,
	sync::{
		Arc, Mutex, PoisonError,
		atomic::{AtomicBool, Ordering},
	},
	time::Duration,
};

use async_trait::async_trait;
use clap::ValueEnum;
use futures::{StreamExt, stream::BoxStream};
use rmcp::{
	ClientLifecycleMode, ClientServiceExt, Peer, RoleClient, ServiceError,
	model::{
		ArgumentInfo, CallToolRequestParams, CallToolResponse, CancelTaskParams,
		CompleteRequestParams, CompletionInfo, GetPromptRequestParams, GetPromptResult,
		GetTaskParams, GetTaskResult, JsonObject, LoggingLevel, Prompt, ReadResourceRequestParams,
		ReadResourceResult, Reference, Resource, ResourceTemplate, ServerNotification,
		ServerPeerInfo, SetLevelRequestParams, SubscribeRequestParams, SubscriptionFilter, Tool,
		UnsubscribeRequestParams,
	},
	service::RunningService,
	transport::{StreamableHttpClientTransport, TokioChildProcess},
};
use tokio::{
	io::{AsyncBufReadExt, BufReader},
	process::{ChildStderr, Command},
	task::JoinHandle,
};
use url::Url;

use crate::{
	client::{DemoClient, Era},
	terminal::Terminal,
};

/// How many of the last lines of a stdio server's standard error are kept.
pub const KEPT_LINES: usize = 20;

/// How long a stdio server that failed to connect gets to end its standard error.
const EXIT_WAIT: Duration = Duration::from_secs(5);

/// The Windows process creation flag that starts a process group, in which Ctrl+C is ignored.
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// The requests the host sends to the server.
#[cfg_attr(feature = "mocks", mockall::automock)]
#[async_trait]
pub trait Connection: Send + Sync {
	/// The transport the connection runs over.
	fn transport(&self) -> Transport;

	/// The server as the connection found it: its identity, the negotiated revision, its
	/// capabilities and its instructions.
	fn server(&self) -> ServerPeerInfo;

	/// `tools/list`, every page.
	async fn list_tools(&self) -> Result<Vec<Tool>, ServiceError>;

	/// One `tools/call` request, answered with a result, an `input_required` result or a task.
	async fn call_tool_once(
		&self,
		request: CallToolRequestParams,
	) -> Result<CallToolResponse, ServiceError>;

	/// `resources/list`, every page.
	async fn list_resources(&self) -> Result<Vec<Resource>, ServiceError>;

	/// `resources/templates/list`, every page.
	async fn list_resource_templates(&self) -> Result<Vec<ResourceTemplate>, ServiceError>;

	/// `resources/read`.
	async fn read_resource(&self, uri: &str) -> Result<ReadResourceResult, ServiceError>;

	/// `prompts/list`, every page.
	async fn list_prompts(&self) -> Result<Vec<Prompt>, ServiceError>;

	/// `prompts/get`.
	async fn get_prompt(
		&self,
		name: &str,
		arguments: JsonObject,
	) -> Result<GetPromptResult, ServiceError>;

	/// `completion/complete`.
	async fn complete(
		&self,
		reference: Reference,
		argument: ArgumentInfo,
	) -> Result<CompletionInfo, ServiceError>;

	/// `logging/setLevel`, which 2026-07-28 deprecates.
	async fn set_level(&self, level: LoggingLevel) -> Result<(), ServiceError>;

	/// `tasks/get`.
	async fn get_task(&self, task_id: &str) -> Result<GetTaskResult, ServiceError>;

	/// `tasks/cancel`.
	async fn cancel_task(&self, task_id: &str) -> Result<(), ServiceError>;

	/// `subscriptions/listen` with `filter`, once the server has acknowledged it.
	async fn listen(&self, filter: SubscriptionFilter) -> Result<Listening, ServiceError>;

	/// `resources/subscribe`, which 2026-07-28 replaces with `subscriptions/listen`.
	async fn subscribe(&self, uri: &str) -> Result<(), ServiceError>;

	/// `resources/unsubscribe`, which 2026-07-28 replaces with `subscriptions/listen`.
	async fn unsubscribe(&self, uri: &str) -> Result<(), ServiceError>;
}

/// A `subscriptions/listen` stream the server has acknowledged. Dropping it cancels it.
pub struct Listening {
	/// What the server follows of the filter asked for.
	pub acknowledged: SubscriptionFilter,
	/// The notifications of the stream, until it ends: when the server ends it, when the
	/// connection closes, or when the stream fails.
	pub notifications: BoxStream<'static, ServerNotification>,
}

/// How the host reaches the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Transport {
	/// The host starts the server and speaks over its standard input and output.
	Stdio,
	/// The host sends its requests to the server's URL.
	Http,
}

impl fmt::Display for Transport {
	fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
		formatter.write_str(match self {
			Self::Stdio => "stdio",
			Self::Http => "Streamable HTTP",
		})
	}
}

/// The server to connect to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
	/// A server the host starts as `<binary> --config <config> serve --transport stdio` in
	/// `working_directory`.
	Stdio {
		binary: PathBuf,
		config: PathBuf,
		working_directory: PathBuf,
	},
	/// A server at `url`, over Streamable HTTP.
	Http { url: Url },
}

/// Why the host could not connect.
#[derive(Debug, thiserror::Error)]
#[error("{reason}")]
pub struct ConnectError {
	/// What failed, naming the server.
	pub reason: String,
	/// The last lines a stdio server wrote to its standard error before it ended; empty over
	/// HTTP.
	pub server_output: Vec<String>,
}

/// The connection over rmcp's client, the only part of the host that sends its requests.
pub struct RmcpConnection {
	peer: Peer<RoleClient>,
	server: Arc<ServerPeerInfo>,
	transport: Transport,
	/// Taken out when the connection closes.
	service: Mutex<Option<RunningService<RoleClient, DemoClient>>>,
	/// The standard error of a stdio server.
	output: Option<ServerOutput>,
}

impl RmcpConnection {
	/// Connects `client` to `target` in the client's era: 2026-07-28 with `server/discover`,
	/// 2025-11-25 with the initialize handshake. A stdio server's standard error is kept rather
	/// than shown; when the server exits while connected, its last lines are printed through
	/// `terminal`.
	///
	/// # Errors
	/// When the stdio server cannot start, or the connection fails; with the last lines of the
	/// stdio server's standard error.
	pub async fn connect(
		target: &Target,
		client: DemoClient,
		terminal: Arc<dyn Terminal>,
	) -> Result<Self, ConnectError> {
		let lifecycle = match client.era() {
			Era::Modern => ClientLifecycleMode::Discover {
				preferred_versions: vec![Era::Modern.protocol_version()],
			},
			Era::Legacy => ClientLifecycleMode::Initialize,
		};
		match target {
			Target::Stdio {
				binary,
				config,
				working_directory,
			} => {
				let mut command = Command::new(binary);
				command
					.arg("--config")
					.arg(config)
					.args(["serve", "--transport", "stdio"])
					.current_dir(working_directory);
				// Ctrl+C cancels the host's command; in the host's process group it would also
				// reach the server, which stops on it.
				#[cfg(unix)]
				command.process_group(0);
				#[cfg(windows)]
				command.creation_flags(CREATE_NEW_PROCESS_GROUP);
				let (process, stderr) = TokioChildProcess::builder(command)
					.stderr(Stdio::piped())
					.spawn()
					.map_err(|error| ConnectError {
						reason: format!("cannot start {}: {error}", binary.display()),
						server_output: Vec::new(),
					})?;
				let output = ServerOutput::drain(stderr, terminal);
				match client.serve_with_lifecycle(process, lifecycle).await {
					Ok(service) => Ok(Self::new(service, Transport::Stdio, Some(output))),
					Err(error) => Err(ConnectError {
						reason: format!(
							"cannot connect to the server started from {}: {error}",
							binary.display()
						),
						server_output: output.last_lines_after_exit().await,
					}),
				}
			}
			Target::Http { url } => {
				let transport = StreamableHttpClientTransport::from_uri(url.as_str());
				let service = client
					.serve_with_lifecycle(transport, lifecycle)
					.await
					.map_err(|error| ConnectError {
						reason: format!("cannot connect to {url}: {error}"),
						server_output: Vec::new(),
					})?;
				Ok(Self::new(service, Transport::Http, None))
			}
		}
	}

	fn new(
		service: RunningService<RoleClient, DemoClient>,
		transport: Transport,
		output: Option<ServerOutput>,
	) -> Self {
		if let Some(output) = &output {
			output.connected.store(true, Ordering::Release);
		}
		Self {
			peer: service.peer().clone(),
			server: service
				.peer_info()
				.expect("a connected client knows its server"),
			transport,
			service: Mutex::new(Some(service)),
			output,
		}
	}

	/// Closes the connection, which stops a stdio server.
	pub async fn close(&self) {
		if let Some(output) = &self.output {
			output.connected.store(false, Ordering::Release);
		}
		let service = self
			.service
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.take();
		if let Some(service) = service {
			// The connection is over either way.
			let _ = service.cancel().await;
		}
	}
}

#[async_trait]
impl Connection for RmcpConnection {
	fn transport(&self) -> Transport {
		self.transport
	}

	fn server(&self) -> ServerPeerInfo {
		self.server.as_ref().clone()
	}

	async fn list_tools(&self) -> Result<Vec<Tool>, ServiceError> {
		self.peer.list_all_tools().await
	}

	async fn call_tool_once(
		&self,
		request: CallToolRequestParams,
	) -> Result<CallToolResponse, ServiceError> {
		self.peer.call_tool_once(request).await
	}

	async fn list_resources(&self) -> Result<Vec<Resource>, ServiceError> {
		self.peer.list_all_resources().await
	}

	async fn list_resource_templates(&self) -> Result<Vec<ResourceTemplate>, ServiceError> {
		self.peer.list_all_resource_templates().await
	}

	async fn read_resource(&self, uri: &str) -> Result<ReadResourceResult, ServiceError> {
		self.peer
			.read_resource(ReadResourceRequestParams::new(uri))
			.await
	}

	async fn list_prompts(&self) -> Result<Vec<Prompt>, ServiceError> {
		self.peer.list_all_prompts().await
	}

	async fn get_prompt(
		&self,
		name: &str,
		arguments: JsonObject,
	) -> Result<GetPromptResult, ServiceError> {
		self.peer
			.get_prompt(GetPromptRequestParams::new(name).with_arguments(arguments))
			.await
	}

	async fn complete(
		&self,
		reference: Reference,
		argument: ArgumentInfo,
	) -> Result<CompletionInfo, ServiceError> {
		let result = self
			.peer
			.complete(CompleteRequestParams::new(reference, argument))
			.await?;
		Ok(result.completion)
	}

	async fn set_level(&self, level: LoggingLevel) -> Result<(), ServiceError> {
		self.peer.set_level(SetLevelRequestParams::new(level)).await
	}

	async fn get_task(&self, task_id: &str) -> Result<GetTaskResult, ServiceError> {
		self.peer.get_task(GetTaskParams::new(task_id)).await
	}

	async fn cancel_task(&self, task_id: &str) -> Result<(), ServiceError> {
		self.peer.cancel_task(CancelTaskParams::new(task_id)).await
	}

	async fn listen(&self, filter: SubscriptionFilter) -> Result<Listening, ServiceError> {
		let subscription = self.peer.listen(filter).await?;
		let acknowledged = subscription.acknowledged().clone();
		// A failed stream ends like any other: the subscription cancels itself on the error.
		let notifications = futures::stream::unfold(subscription, |mut subscription| async move {
			match subscription.next().await {
				Ok(Some(notification)) => Some((notification, subscription)),
				Ok(None) | Err(_) => None,
			}
		});
		Ok(Listening {
			acknowledged,
			notifications: notifications.boxed(),
		})
	}

	async fn subscribe(&self, uri: &str) -> Result<(), ServiceError> {
		self.peer.subscribe(SubscribeRequestParams::new(uri)).await
	}

	async fn unsubscribe(&self, uri: &str) -> Result<(), ServiceError> {
		self.peer
			.unsubscribe(UnsubscribeRequestParams::new(uri))
			.await
	}
}

/// The standard error of a stdio server, read to its end by a task of its own, which keeps the
/// last [`KEPT_LINES`] lines. The server's logs would bury the session, so they are shown only
/// when the server exits while connected, or fails to connect.
struct ServerOutput {
	lines: Arc<Mutex<VecDeque<String>>>,
	/// Whether the connection is open, so that the end of the output means the server exited.
	connected: Arc<AtomicBool>,
	drained: JoinHandle<()>,
}

impl ServerOutput {
	fn drain(stderr: Option<ChildStderr>, terminal: Arc<dyn Terminal>) -> Self {
		let lines = Arc::new(Mutex::new(VecDeque::with_capacity(KEPT_LINES)));
		let connected = Arc::new(AtomicBool::new(false));
		let kept = Arc::clone(&lines);
		let watched = Arc::clone(&connected);
		let drained = tokio::spawn(async move {
			let Some(stderr) = stderr else {
				return;
			};
			let mut reader = BufReader::new(stderr);
			let mut line = Vec::new();
			// Bytes rather than text, so that output that is not UTF-8 is still drained.
			while reader
				.read_until(b'\n', &mut line)
				.await
				.is_ok_and(|read| read > 0)
			{
				let text = String::from_utf8_lossy(&line).trim_end().to_owned();
				let mut lines = kept.lock().unwrap_or_else(PoisonError::into_inner);
				if lines.len() == KEPT_LINES {
					lines.pop_front();
				}
				lines.push_back(text);
				line.clear();
			}
			if watched.load(Ordering::Acquire) {
				let lines = kept.lock().unwrap_or_else(PoisonError::into_inner);
				let mut text = "The server exited. Its last lines:".to_owned();
				for line in lines.iter() {
					text.push('\n');
					text.push_str(line);
				}
				terminal.print(&text);
			}
		});
		Self {
			lines,
			connected,
			drained,
		}
	}

	/// The last lines, once the server has ended its output; a server that failed to connect is
	/// stopped as its transport drops.
	async fn last_lines_after_exit(self) -> Vec<String> {
		// A server that keeps its output open past the wait leaves the lines read so far.
		let _ = tokio::time::timeout(EXIT_WAIT, self.drained).await;
		self.lines
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.iter()
			.cloned()
			.collect()
	}
}
