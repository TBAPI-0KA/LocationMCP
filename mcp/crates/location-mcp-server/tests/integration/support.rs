//! Shared helpers: the handler over an in-memory duplex, a client of either era, bounded waits.

use std::{future::Future, io, path::Path, sync::Arc, time::Duration};

use location_client::service::{LocationService, MockLocationService};
use location_mcp_server::{
	LocationMcpServer,
	batch::{Batches, watcher::MockJobWatcher},
	elicitation::state::{RequestStates, STATE_TTL},
	files::MockFileAccess,
	subscriptions::{SubscriptionHub, hub::InMemorySubscriptionHub},
};
use rmcp::{
	ClientHandler, ClientLifecycleMode, ClientServiceExt, ErrorData, RoleClient, ServiceError,
	ServiceExt,
	model::{
		CallToolRequestParams, CallToolResult, ClientConfig, ProtocolVersion, RequestStateCodec,
		Resource,
	},
	service::RunningService,
};
use serde_json::Value;

pub type Client = RunningService<RoleClient, ClientConfig>;

const DEADLINE: Duration = Duration::from_secs(10);
/// How often a wait for a condition looks again.
const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// The two protocol eras the server serves.
pub const ERAS: [Era; 2] = [Era::Modern, Era::Legacy];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Era {
	/// 2026-07-28, through `server/discover`.
	Modern,
	/// 2025-11-25, through the initialize handshake.
	Legacy,
}

impl Era {
	pub fn version(self) -> ProtocolVersion {
		match self {
			Self::Modern => ProtocolVersion::V_2026_07_28,
			Self::Legacy => ProtocolVersion::V_2025_11_25,
		}
	}

	/// The configuration of a client of this era.
	pub fn client_config(self) -> ClientConfig {
		match self {
			Self::Modern => ClientConfig::default(),
			Self::Legacy => ClientConfig::default().with_protocol_version(self.version()),
		}
	}
}

/// Serves a handler on `service` and `subscriptions` over an in-memory duplex and returns the
/// client end.
pub fn spawn_server(
	service: &Arc<dyn LocationService>,
	subscriptions: &Arc<dyn SubscriptionHub>,
) -> tokio::io::DuplexStream {
	spawn_server_with_buffer(service, subscriptions, 64 * 1024)
}

/// [`spawn_server`] over a duplex that holds at most `buffer` bytes each way, so the server's
/// writes soon wait for a client that stops reading.
pub fn spawn_server_with_buffer(
	service: &Arc<dyn LocationService>,
	subscriptions: &Arc<dyn SubscriptionHub>,
	buffer: usize,
) -> tokio::io::DuplexStream {
	serve(
		LocationMcpServer::new(
			"dev",
			service,
			subscriptions,
			&unused_batches(),
			&request_states(),
		),
		buffer,
	)
}

/// Serves `handler` over an in-memory duplex that holds at most `buffer` bytes each way, and
/// returns the client end.
pub fn serve(handler: LocationMcpServer, buffer: usize) -> tokio::io::DuplexStream {
	let (server_io, client_io) = tokio::io::duplex(buffer);
	tokio::spawn(async move {
		let running = handler.serve(server_io).await?;
		running.waiting().await?;
		anyhow::Ok(())
	});
	client_io
}

/// The sealing of the questions' state, with a fixed key and the server's time to live.
pub fn request_states() -> RequestStates {
	RequestStates::new(
		RequestStateCodec::try_new([7; 32]).expect("a key of 32 bytes"),
		STATE_TTL,
	)
}

/// What the batch tools need, for a test that must not use it: the mocks have no expectations.
pub fn unused_batches() -> Batches {
	Batches {
		files: Arc::new(MockFileAccess::new()),
		watcher: Arc::new(MockJobWatcher::new()),
		poll_interval: Duration::from_secs(1),
	}
}

/// `handler`, a client of `era`, connected over `io`.
pub async fn connect_client<H: ClientHandler>(
	io: tokio::io::DuplexStream,
	era: Era,
	handler: H,
) -> RunningService<RoleClient, H> {
	let lifecycle = match era {
		Era::Modern => ClientLifecycleMode::Discover {
			preferred_versions: vec![era.version()],
		},
		Era::Legacy => ClientLifecycleMode::Initialize,
	};
	within("connect", handler.serve_with_lifecycle(io, lifecycle))
		.await
		.expect("connected client")
}

/// A client of `era` connected to a handler on `service`.
pub async fn connect(service: Arc<dyn LocationService>, era: Era) -> Client {
	let hub: Arc<dyn SubscriptionHub> = Arc::new(InMemorySubscriptionHub::default());
	let io = spawn_server(&service, &hub);
	connect_client(io, era, era.client_config()).await
}

/// A client of `era` whose service must not be called: the mock has no expectations.
pub async fn connect_without_service(era: Era) -> Client {
	connect(Arc::new(MockLocationService::new()), era).await
}

/// Calls `name` with `arguments`, a JSON object: its result, or the protocol error it answered.
pub async fn try_call<H: ClientHandler>(
	client: &RunningService<RoleClient, H>,
	name: &'static str,
	arguments: Value,
) -> Result<CallToolResult, ErrorData> {
	let Value::Object(arguments) = arguments else {
		panic!("tool arguments are an object");
	};
	let request = CallToolRequestParams::new(name).with_arguments(arguments);
	match within(name, client.call_tool(request)).await {
		Ok(result) => Ok(result),
		Err(ServiceError::McpError(error)) => Err(error),
		Err(error) => panic!("{name}: {error}"),
	}
}

/// Calls `name` with `arguments`, a JSON object; a protocol error fails the test.
pub async fn call<H: ClientHandler>(
	client: &RunningService<RoleClient, H>,
	name: &'static str,
	arguments: Value,
) -> CallToolResult {
	try_call(client, name, arguments)
		.await
		.unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The text of a result's only content block.
pub fn text(result: &CallToolResult) -> &str {
	match result.content.as_slice() {
		[block] => &block.as_text().expect("text content").text,
		blocks => panic!("expected one content block, got {blocks:?}"),
	}
}

/// The text of an `isError` result.
pub fn error_text(result: &CallToolResult) -> &str {
	assert_eq!(result.is_error, Some(true), "{result:?}");
	assert_eq!(result.structured_content, None, "{result:?}");
	text(result)
}

/// The structured content of a successful result, checked against its text copy, the first
/// content block.
pub fn structured(result: &CallToolResult) -> &Value {
	assert_eq!(result.is_error, Some(false), "{result:?}");
	let structured = result
		.structured_content
		.as_ref()
		.expect("structured content");
	let text = &result
		.content
		.first()
		.and_then(|block| block.as_text())
		.expect("a text copy first")
		.text;
	let copy: Value = serde_json::from_str(text).expect("the text is JSON");
	assert_eq!(&copy, structured, "the text copies the structured content");
	structured
}

/// The `resource_link` items of a result, after its text copy.
pub fn links(result: &CallToolResult) -> Vec<&Resource> {
	result
		.content
		.iter()
		.skip(1)
		.map(|block| block.as_resource_link().expect("a resource link"))
		.collect()
}

/// Fails the test instead of hanging it.
pub async fn within<T>(what: &str, future: impl Future<Output = T>) -> T {
	tokio::time::timeout(DEADLINE, future)
		.await
		.unwrap_or_else(|_| panic!("timed out: {what}"))
}

/// Waits until `condition` holds, looking again every few milliseconds, within the deadline.
pub async fn eventually(what: &str, condition: impl Fn() -> bool) {
	within(what, async {
		while !condition() {
			tokio::time::sleep(POLL_INTERVAL).await;
		}
	})
	.await;
}

/// Links the directory `link` to `target`: a directory junction on Windows, which needs no
/// privilege there, unlike a symbolic link.
#[cfg(windows)]
pub fn link_directory(target: &Path, link: &Path) -> io::Result<()> {
	junction::create(target, link)
}

/// Links the directory `link` to `target` with a symbolic link.
#[cfg(unix)]
pub fn link_directory(target: &Path, link: &Path) -> io::Result<()> {
	std::os::unix::fs::symlink(target, link)
}
