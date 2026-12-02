//! The stdio transport.

use location_mcp_server::LocationMcpServer;
use rmcp::{ServiceExt, service::ServerInitializeError, transport::stdio};
use tokio_util::sync::CancellationToken;

/// Serves MCP with `handler` over stdin and stdout until stdin closes or `shutdown` fires.
///
/// # Errors
/// When the MCP session cannot start or ends abnormally.
pub async fn serve(
	version: &str,
	handler: LocationMcpServer,
	shutdown: CancellationToken,
) -> anyhow::Result<()> {
	tracing::info!(version, "serving MCP on stdio");
	let running = match handler.serve_with_ct(stdio(), shutdown).await {
		Ok(running) => running,
		// A 2026-07-28 client never sends `initialize`, so rmcp serves its whole session
		// inside the start-up call; closing stdin or shutting down is how that session ends.
		Err(ServerInitializeError::ConnectionClosed(_) | ServerInitializeError::Cancelled) => {
			tracing::info!("stdio session ended");
			return Ok(());
		}
		Err(error) => return Err(error.into()),
	};
	let reason = running.waiting().await?;
	tracing::info!(?reason, "stdio session ended");
	Ok(())
}
