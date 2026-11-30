//! The Streamable HTTP transport: `/mcp` behind host and origin allowlists, and `/health`, both
//! within the request limits.

use std::{sync::Arc, time::Duration};

use axum::{
	Router,
	body::Body,
	extract::{Request, State},
	http::StatusCode,
	middleware::{self, Next},
	response::{IntoResponse, Response},
	routing::get,
	serve::Listener,
};
use http_body_util::{BodyExt, LengthLimitError, Limited};
use hyper::server::conn::http1;
use hyper_util::{
	rt::{TokioIo, TokioTimer},
	server::graceful::GracefulShutdown,
	service::TowerToHyperService,
};
use location_client::service::LocationService;
use location_mcp_server::LocationMcpServer;
use rmcp::transport::streamable_http_server::{
	StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use crate::config::HttpConfig;

/// Builds the router; cancelling `shutdown` closes the MCP sessions and their streams.
pub fn router(
	config: &HttpConfig,
	version: &str,
	service: &Arc<dyn LocationService>,
	shutdown: &CancellationToken,
) -> Router {
	let mcp_config = StreamableHttpServerConfig::default()
		.with_allowed_hosts(config.allowed_hosts.clone())
		.with_allowed_origins(config.allowed_origins.clone())
		.enforce_origin_validation()
		// rmcp checks the body again, against 4 MiB unless it is given the same limit.
		.with_max_request_body_bytes(config.max_body_bytes)
		.with_cancellation_token(shutdown.child_token());
	// Stateless requests call the factory each time, so it clones one prebuilt handler.
	let handler = LocationMcpServer::new(version, service);
	let mcp: StreamableHttpService<LocationMcpServer, LocalSessionManager> =
		StreamableHttpService::new(
			move || Ok(handler.clone()),
			Arc::new(LocalSessionManager::default()),
			mcp_config,
		);
	let health_body = version.to_owned();
	let limits = RequestLimits {
		max_body_bytes: config.max_body_bytes,
		receive_timeout: config.receive_timeout(),
	};
	Router::new()
		.route("/health", get(move || async move { health_body }))
		.nest_service("/mcp", mcp)
		.layer(middleware::from_fn_with_state(limits, receive_body))
}

/// The size of a request body, and the time to receive it.
#[derive(Debug, Clone, Copy)]
struct RequestLimits {
	max_body_bytes: usize,
	receive_timeout: Duration,
}

/// Receives the whole body before the request goes on, answering 413 above the size limit and 408
/// when it does not arrive in time: rmcp reads a body without a deadline, so a stalled one would
/// hold the request open. Only receiving is timed, never the response.
async fn receive_body(
	State(limits): State<RequestLimits>,
	request: Request,
	next: Next,
) -> Response {
	let (parts, body) = request.into_parts();
	let received = tokio::time::timeout(
		limits.receive_timeout,
		Limited::new(body, limits.max_body_bytes).collect(),
	)
	.await;
	match received {
		Ok(Ok(body)) => {
			next.run(Request::from_parts(parts, Body::from(body.to_bytes())))
				.await
		}
		Ok(Err(error)) if error.is::<LengthLimitError>() => (
			StatusCode::PAYLOAD_TOO_LARGE,
			format!("request body exceeds {} bytes", limits.max_body_bytes),
		)
			.into_response(),
		Ok(Err(_)) => (StatusCode::BAD_REQUEST, "request body could not be read").into_response(),
		Err(_) => (
			StatusCode::REQUEST_TIMEOUT,
			"request body not received in time",
		)
			.into_response(),
	}
}

/// Serves `router` on `listener` until `shutdown` fires, then lets open streams close for
/// the configured grace period. A connection that has not sent the complete headers of a request
/// within the receive timeout, an idle one between requests included, is closed.
///
/// # Errors
/// When the address of `listener` cannot be read.
pub async fn serve(
	mut listener: TcpListener,
	router: Router,
	shutdown: CancellationToken,
	config: &HttpConfig,
) -> anyhow::Result<()> {
	tracing::info!(addr = %listener.local_addr()?, "serving MCP on HTTP");
	// `axum::serve` takes no configuration, and hyper needs a timer to time the headers.
	let mut http = http1::Builder::new();
	http.timer(TokioTimer::new())
		.header_read_timeout(config.receive_timeout());
	let connections = GracefulShutdown::new();
	loop {
		let (stream, _) = tokio::select! {
			accepted = Listener::accept(&mut listener) => accepted,
			() = shutdown.cancelled() => break,
		};
		let service = TowerToHyperService::new(router.clone());
		let connection = connections.watch(http.serve_connection(TokioIo::new(stream), service));
		tokio::spawn(async move {
			if let Err(error) = connection.await {
				tracing::debug!(%error, "connection closed with an error");
			}
		});
	}
	drop(listener);
	tokio::select! {
		() = connections.shutdown() => {}
		() = tokio::time::sleep(config.shutdown_grace()) => tracing::warn!(
			grace_ms = config.shutdown_grace_ms,
			"shutdown grace period expired with connections still open"
		),
	}
	Ok(())
}
