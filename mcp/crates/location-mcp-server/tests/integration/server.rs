//! Both protocol eras against the same handler over an in-memory duplex.

use location_mcp_server::{LocationMcpServer, SERVER_INSTRUCTIONS, SERVER_NAME, SERVER_TITLE};
use rmcp::{
	ClientLifecycleMode, ClientServiceExt, RoleClient, ServiceExt,
	model::{ClientConfig, ProtocolVersion},
	service::RunningService,
};

fn spawn_server() -> tokio::io::DuplexStream {
	let (server_io, client_io) = tokio::io::duplex(64 * 1024);
	tokio::spawn(async move {
		let running = LocationMcpServer::new("dev").serve(server_io).await?;
		running.waiting().await?;
		anyhow::Ok(())
	});
	client_io
}

fn assert_identity(client: &RunningService<RoleClient, ClientConfig>, era: &ProtocolVersion) {
	let info = client.peer_info().expect("server peer info");
	assert_eq!(&info.protocol_version, era);
	let server = info.server_info.as_ref().expect("server implementation");
	assert_eq!(server.name, SERVER_NAME);
	assert_eq!(server.title.as_deref(), Some(SERVER_TITLE));
	assert_eq!(server.version, "dev");
	assert_eq!(info.instructions.as_deref(), Some(SERVER_INSTRUCTIONS));
}

#[tokio::test]
async fn legacy_client_initializes_with_2025_11_25() -> anyhow::Result<()> {
	let era = ProtocolVersion::V_2025_11_25;
	let client = ClientConfig::default()
		.with_protocol_version(era.clone())
		.serve_with_lifecycle(spawn_server(), ClientLifecycleMode::Initialize)
		.await?;
	assert_identity(&client, &era);
	client.cancel().await?;
	Ok(())
}

#[tokio::test]
async fn modern_client_discovers_with_2026_07_28() -> anyhow::Result<()> {
	let era = ProtocolVersion::V_2026_07_28;
	let client = ClientConfig::default()
		.serve_with_lifecycle(
			spawn_server(),
			ClientLifecycleMode::Discover {
				preferred_versions: vec![era.clone()],
			},
		)
		.await?;
	assert_identity(&client, &era);
	client.cancel().await?;
	Ok(())
}
