//! Both protocol eras against the same handler over an in-memory duplex.

use location_mcp_server::{LISTING_TTL_MS, SERVER_INSTRUCTIONS, SERVER_NAME, SERVER_TITLE};
use rmcp::model::{CacheScope, ClientConfig, ErrorCode, RequestMetaObject};

use crate::support::{Client, ERAS, Era, connect_without_service, try_call, within};

fn assert_identity(client: &Client, era: Era) {
	let info = client.peer_info().expect("server peer info");
	assert_eq!(info.protocol_version, era.version());
	let server = info.server_info.as_ref().expect("server implementation");
	assert_eq!(server.name, SERVER_NAME);
	assert_eq!(server.title.as_deref(), Some(SERVER_TITLE));
	assert_eq!(server.version, "dev");
	assert_eq!(info.instructions.as_deref(), Some(SERVER_INSTRUCTIONS));
}

#[tokio::test]
async fn legacy_client_initializes_with_2025_11_25() -> anyhow::Result<()> {
	let client = connect_without_service(Era::Legacy).await;
	assert_identity(&client, Era::Legacy);
	client.cancel().await?;
	Ok(())
}

#[tokio::test]
async fn modern_client_discovers_with_2026_07_28() -> anyhow::Result<()> {
	let client = connect_without_service(Era::Modern).await;
	assert_identity(&client, Era::Modern);
	client.cancel().await?;
	Ok(())
}

#[tokio::test]
async fn discovery_may_be_cached_publicly_for_five_minutes() {
	let client = connect_without_service(Era::Modern).await;
	let config = ClientConfig::default();
	let meta = RequestMetaObject::with_client_context(
		Era::Modern.version(),
		config.client_info,
		config.capabilities,
	);
	let result = within("discover", client.peer().discover(meta))
		.await
		.expect("discovery");
	assert_eq!(result.ttl_ms, LISTING_TTL_MS);
	assert_eq!(result.cache_scope, CacheScope::Public);
}

#[tokio::test]
async fn instructions_are_short_name_every_tool_and_match_in_both_eras() {
	let mut texts = Vec::new();
	for era in ERAS {
		let client = connect_without_service(era).await;
		let info = client.peer_info().expect("server peer info");
		texts.push(info.instructions.clone().expect("instructions"));
	}
	assert_eq!(texts[0], texts[1]);
	let instructions = &texts[0];
	assert!(
		instructions.chars().count() < 4096,
		"{}",
		instructions.len()
	);
	for tool in [
		"convert_coordinates",
		"measure_distance",
		"find_destination",
		"measure_area",
		"list_places",
		"find_nearby_places",
		"create_place",
		"update_place",
		"delete_place",
		"convert_points",
		"convert_file",
	] {
		assert!(instructions.contains(tool), "{tool}");
	}
}

#[tokio::test]
async fn an_unknown_tool_is_a_protocol_error_in_both_eras() {
	for era in ERAS {
		let client = connect_without_service(era).await;
		let error = try_call(&client, "teleport", serde_json::json!({}))
			.await
			.expect_err("an unknown tool");
		assert_eq!(error.code, ErrorCode::INVALID_PARAMS, "{era:?}");
	}
}

#[tokio::test]
async fn both_eras_declare_the_same_capabilities_but_logging_which_initialize_alone_declares() {
	let mut declared = Vec::new();
	for era in ERAS {
		let client = connect_without_service(era).await;
		let info = client.peer_info().expect("server peer info");
		declared.push(serde_json::to_value(&info.capabilities).expect("capabilities"));
	}
	let [discovered, mut initialized] = <[_; 2]>::try_from(declared).expect("two eras");
	let logging = initialized
		.as_object_mut()
		.expect("an object")
		.remove("logging");
	assert_eq!(logging, Some(serde_json::json!({})));
	assert_eq!(discovered, initialized);
	assert_eq!(
		discovered["extensions"]["io.modelcontextprotocol/tasks"],
		serde_json::json!({})
	);
	insta::assert_json_snapshot!("server_capabilities", discovered);
}
