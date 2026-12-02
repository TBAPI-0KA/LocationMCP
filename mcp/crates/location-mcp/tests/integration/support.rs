//! Shared helpers: a server on an ephemeral port, a configuration file for the binary, bounded waits.

use std::{
	future::Future,
	net::SocketAddr,
	path::{Path, PathBuf},
	sync::Arc,
	time::Duration,
};

use location_client::service::{LocationService, MockLocationService};
use location_mcp::{config::HttpConfig, http};
use location_mcp_server::{
	LocationMcpServer,
	batch::{Batches, watcher::MockJobWatcher},
	elicitation::state::{RequestStates, STATE_TTL},
	files::MockFileAccess,
	subscriptions::{SubscriptionHub, hub::InMemorySubscriptionHub},
};
use rmcp::model::RequestStateCodec;
use tokio::{net::TcpListener, task::JoinHandle};
use tokio_util::sync::CancellationToken;

pub const ALLOWED_ORIGIN: &str = "http://localhost:6274";
pub const VERSION: &str = "dev";
pub const GRACE_MS: u64 = 5000;
pub const MAX_BODY_BYTES: usize = 1_048_576;
/// Short, so that a stalled request is cut off soon; it closes a connection idle that long too.
pub const RECEIVE_TIMEOUT_MS: u64 = 1000;
/// The key of the tests' request states: 32 bytes, the base64 of `[request_state] key`.
pub const REQUEST_STATE_KEY: [u8; 32] = [7; 32];
/// [`REQUEST_STATE_KEY`] as the configuration writes it.
pub const REQUEST_STATE_KEY_BASE64: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=";
const DEADLINE: Duration = Duration::from_secs(10);
/// How often a wait for a condition looks again.
const POLL_INTERVAL: Duration = Duration::from_millis(10);

pub struct RunningServer {
	pub addr: SocketAddr,
	pub shutdown: CancellationToken,
	pub task: JoinHandle<anyhow::Result<()>>,
}

impl RunningServer {
	pub fn url(&self, path: &str) -> String {
		format!("http://{}{path}", self.addr)
	}
}

pub fn http_config(bind: SocketAddr) -> HttpConfig {
	HttpConfig {
		bind,
		allowed_hosts: vec!["127.0.0.1".to_owned(), "localhost".to_owned()],
		allowed_origins: vec![ALLOWED_ORIGIN.to_owned()],
		shutdown_grace_ms: GRACE_MS,
		max_body_bytes: MAX_BODY_BYTES,
		receive_timeout_ms: RECEIVE_TIMEOUT_MS,
	}
}

/// A server whose location service must not be called: the mock has no expectations.
pub async fn start_server() -> RunningServer {
	start_server_with(
		Arc::new(MockLocationService::new()),
		Arc::new(InMemorySubscriptionHub::default()),
	)
	.await
}

pub async fn start_server_with(
	service: Arc<dyn LocationService>,
	subscriptions: Arc<dyn SubscriptionHub>,
) -> RunningServer {
	start_server_with_batches(service, subscriptions, &unused_batches()).await
}

/// What the batch tools need, for a server whose batch tools are not called: the mocks have no
/// expectations.
pub fn unused_batches() -> Batches {
	Batches {
		files: Arc::new(MockFileAccess::new()),
		watcher: Arc::new(MockJobWatcher::new()),
		poll_interval: Duration::from_secs(1),
	}
}

pub async fn start_server_with_batches(
	service: Arc<dyn LocationService>,
	subscriptions: Arc<dyn SubscriptionHub>,
	batches: &Batches,
) -> RunningServer {
	let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
	let addr = listener.local_addr().expect("local address");
	let config = http_config(addr);
	let shutdown = CancellationToken::new();
	let states = RequestStates::new(
		RequestStateCodec::try_new(REQUEST_STATE_KEY).expect("a key of 32 bytes"),
		STATE_TTL,
	);
	let handler = LocationMcpServer::new(VERSION, &service, &subscriptions, batches, &states);
	let router = http::router(&config, VERSION, handler, &shutdown);
	let token = shutdown.clone();
	let task = tokio::spawn(async move { http::serve(listener, router, token, &config).await });
	RunningServer {
		addr,
		shutdown,
		task,
	}
}

/// A configuration file for the binary that binds, or is checked at, `bind`, calls the location
/// service at `service`, reads files from `directory`, where it is written, and seals request
/// states with [`REQUEST_STATE_KEY`].
pub fn write_config(directory: &Path, bind: SocketAddr, service: SocketAddr) -> PathBuf {
	let path = directory.join("location-mcp.test.toml");
	let text = format!(
		r#"[http]
bind = "{bind}"
allowed_hosts = ["127.0.0.1", "localhost"]
allowed_origins = ["{ALLOWED_ORIGIN}"]
shutdown_grace_ms = {GRACE_MS}
max_body_bytes = {MAX_BODY_BYTES}
receive_timeout_ms = {RECEIVE_TIMEOUT_MS}

[log]
filter = "info,rmcp=warn"
format = "text"

[service]
url = "http://{service}"
request_timeout_ms = 5000

[files]
roots = ["."]
max_bytes = 4194304
max_points = 10000

[tasks]
poll_interval_ms = 1000

[request_state]
key = "{REQUEST_STATE_KEY_BASE64}"
"#
	);
	std::fs::write(&path, text).expect("write configuration");
	path
}

/// An address nothing listens on, until a test binds it.
pub fn free_address() -> SocketAddr {
	let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
	listener.local_addr().expect("local address")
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
