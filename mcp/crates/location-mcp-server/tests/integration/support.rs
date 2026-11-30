//! Shared helpers: the handler over an in-memory duplex, a client of either era, bounded waits.

use std::{future::Future, sync::Arc, time::Duration};

use location_client::service::{LocationService, MockLocationService};
use location_mcp_server::LocationMcpServer;
use rmcp::{
	ClientLifecycleMode, ClientServiceExt, ErrorData, RoleClient, ServiceError, ServiceExt,
	model::{CallToolRequestParams, CallToolResult, ClientConfig, ProtocolVersion},
	service::RunningService,
};
use serde_json::Value;

pub type Client = RunningService<RoleClient, ClientConfig>;

const DEADLINE: Duration = Duration::from_secs(10);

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
}

/// Serves a handler on `service` over an in-memory duplex and returns the client end.
pub fn spawn_server(service: Arc<dyn LocationService>) -> tokio::io::DuplexStream {
	let (server_io, client_io) = tokio::io::duplex(64 * 1024);
	tokio::spawn(async move {
		let running = LocationMcpServer::new("dev", &service)
			.serve(server_io)
			.await?;
		running.waiting().await?;
		anyhow::Ok(())
	});
	client_io
}

/// A client of `era` connected to a handler on `service`.
pub async fn connect(service: Arc<dyn LocationService>, era: Era) -> Client {
	let io = spawn_server(service);
	let connecting = match era {
		Era::Modern => ClientConfig::default().serve_with_lifecycle(
			io,
			ClientLifecycleMode::Discover {
				preferred_versions: vec![era.version()],
			},
		),
		Era::Legacy => ClientConfig::default()
			.with_protocol_version(era.version())
			.serve_with_lifecycle(io, ClientLifecycleMode::Initialize),
	};
	within("connect", connecting)
		.await
		.expect("connected client")
}

/// A client of `era` whose service must not be called: the mock has no expectations.
pub async fn connect_without_service(era: Era) -> Client {
	connect(Arc::new(MockLocationService::new()), era).await
}

/// Calls `name` with `arguments`, a JSON object: its result, or the protocol error it answered.
pub async fn try_call(
	client: &Client,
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
pub async fn call(client: &Client, name: &'static str, arguments: Value) -> CallToolResult {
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

/// The structured content of a successful result, checked against its text copy.
pub fn structured(result: &CallToolResult) -> &Value {
	assert_eq!(result.is_error, Some(false), "{result:?}");
	let structured = result
		.structured_content
		.as_ref()
		.expect("structured content");
	let copy: Value = serde_json::from_str(text(result)).expect("the text is JSON");
	assert_eq!(&copy, structured, "the text copies the structured content");
	structured
}

/// Fails the test instead of hanging it.
pub async fn within<T>(what: &str, future: impl Future<Output = T>) -> T {
	tokio::time::timeout(DEADLINE, future)
		.await
		.unwrap_or_else(|_| panic!("timed out: {what}"))
}
