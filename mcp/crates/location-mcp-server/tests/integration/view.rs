//! The map view through clients of each era, with and without the MCP Apps extension.

use std::sync::Arc;

use location_client::{
	places::{NearbyPlace, NearbyPlaceList, Place, PlaceList},
	service::{LocationService, MockLocationService},
};
use location_mcp_server::{
	LISTING_TTL_MS,
	subscriptions::{SubscriptionHub, hub::InMemorySubscriptionHub},
};
use rmcp::model::{
	CacheScope, ErrorCode, ReadResourceRequestParams, ReadResourceResult, ResourceContents, Tool,
};
use serde_json::{Value, json};

use crate::support::{Client, ERAS, Era, call, connect_client, spawn_server, structured, within};

const UI_EXTENSION: &str = "io.modelcontextprotocol/ui";
const VIEW_URI: &str = "ui://location-mcp/map";
const MAP_TOOLS: [&str; 11] = [
	"list_places",
	"find_nearby_places",
	"create_place",
	"update_place",
	"delete_place",
	"measure_distance",
	"find_destination",
	"measure_area",
	"convert_coordinates",
	"convert_points",
	"convert_file",
];

fn eiffel_tower() -> Place {
	Place {
		id: "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90".to_owned(),
		name: "Eiffel Tower".to_owned(),
		description: None,
		latitude: 48.8584,
		longitude: 2.2945,
		height: 0.0,
		tags: Vec::new(),
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:53.589Z".to_owned(),
	}
}

fn service() -> Arc<dyn LocationService> {
	let mut service = MockLocationService::new();
	service.expect_nearby_places().returning(|_| {
		Ok(NearbyPlaceList {
			items: vec![NearbyPlace {
				place: eiffel_tower(),
				distance: 12.5,
			}],
		})
	});
	service.expect_list_places().returning(|_, _| {
		Ok(PlaceList {
			items: vec![eiffel_tower()],
			next_cursor: None,
		})
	});
	Arc::new(service)
}

/// A client of `era`, declaring the MCP Apps extension when `declares` is set.
async fn client(era: Era, declares: bool) -> Client {
	let hub: Arc<dyn SubscriptionHub> = Arc::new(InMemorySubscriptionHub::default());
	let mut config = era.client_config();
	if declares {
		config.capabilities.extensions = Some(
			[(
				UI_EXTENSION.to_owned(),
				json!({ "mimeTypes": ["text/html;profile=mcp-app"] })
					.as_object()
					.cloned()
					.expect("an object"),
			)]
			.into(),
		);
	}
	connect_client(spawn_server(&service(), &hub), era, config).await
}

async fn clients(era: Era) -> [Client; 2] {
	[client(era, true).await, client(era, false).await]
}

async fn tools(client: &Client) -> Vec<Tool> {
	within("list tools", client.list_all_tools())
		.await
		.expect("tool listing")
}

async fn read_view(client: &Client) -> ReadResourceResult {
	within(
		"read the view",
		client.read_resource(ReadResourceRequestParams::new(VIEW_URI)),
	)
	.await
	.expect("the view")
}

#[tokio::test]
async fn only_the_five_place_tools_carry_the_view_and_both_clients_see_the_same_listing() {
	for era in ERAS {
		let [declaring, silent] = clients(era).await;
		let listing = tools(&declaring).await;
		assert_eq!(listing, tools(&silent).await, "{era:?}");
		for tool in &listing {
			let meta = tool.meta.as_ref().map(|meta| Value::Object(meta.0.clone()));
			let expected = MAP_TOOLS
				.contains(&tool.name.as_ref())
				.then(|| json!({ "ui": { "resourceUri": VIEW_URI } }));
			assert_eq!(meta, expected, "{era:?} {}", tool.name);
		}
	}
}

#[tokio::test]
async fn the_capabilities_declare_the_extension_to_both_clients() {
	for era in ERAS {
		for client in clients(era).await {
			let info = client.peer_info().expect("server peer info");
			let extensions = info.capabilities.extensions.as_ref().expect("extensions");
			assert_eq!(extensions.get(UI_EXTENSION), Some(&serde_json::Map::new()));
		}
	}
}

#[tokio::test]
async fn the_view_is_read_with_its_type_csp_and_hints_by_both_clients() {
	for era in ERAS {
		for client in clients(era).await {
			let result = read_view(&client).await;
			let [
				ResourceContents::TextResourceContents {
					uri,
					mime_type,
					text,
					meta,
				},
			] = result.contents.as_slice()
			else {
				panic!("expected one text content, got {:?}", result.contents);
			};
			assert_eq!(uri, VIEW_URI);
			assert_eq!(mime_type.as_deref(), Some("text/html;profile=mcp-app"));
			assert!(text.starts_with("<!DOCTYPE html>"), "{era:?}");
			assert!(text.contains("https://tile.openstreetmap.org/"), "{era:?}");
			assert_eq!(
				meta.as_ref().map(|meta| Value::Object(meta.0.clone())),
				Some(
					json!({ "ui": { "csp": { "resourceDomains": ["https://tile.openstreetmap.org"] } } })
				),
				"{era:?}"
			);
			let expected = match era {
				Era::Modern => (Some(LISTING_TTL_MS), Some(CacheScope::Public)),
				Era::Legacy => (None, None),
			};
			assert_eq!((result.ttl_ms, result.cache_scope), expected, "{era:?}");
		}
	}
}

#[tokio::test]
async fn another_ui_uri_is_not_a_resource_and_the_view_is_not_listed() {
	for era in ERAS {
		let client = client(era, true).await;
		let uri = "ui://location-mcp/globe";
		let error = within(
			uri,
			client.read_resource(ReadResourceRequestParams::new(uri)),
		)
		.await
		.expect_err("not a resource");
		let rmcp::ServiceError::McpError(error) = error else {
			panic!("expected a protocol error, got {error}");
		};
		let expected = match era {
			Era::Modern => ErrorCode::INVALID_PARAMS,
			Era::Legacy => ErrorCode::RESOURCE_NOT_FOUND,
		};
		assert_eq!(error.code, expected, "{era:?}");
		assert_eq!(error.data, Some(json!({ "uri": uri })), "{era:?}");

		let listed = within("list resources", client.list_all_resources())
			.await
			.expect("resource listing");
		assert!(
			listed
				.iter()
				.all(|resource| !resource.uri.starts_with("ui://")),
			"{era:?}"
		);
	}
}

#[tokio::test]
async fn a_tool_answers_both_clients_alike() {
	for era in ERAS {
		let [declaring, silent] = clients(era).await;
		let arguments = json!({ "latitude": 48.8584, "longitude": 2.2945, "radius": 100 });
		let first = call(&declaring, "find_nearby_places", arguments.clone()).await;
		let second = call(&silent, "find_nearby_places", arguments).await;
		assert_eq!(first.content, second.content, "{era:?}");
		assert_eq!(structured(&first), structured(&second), "{era:?}");
	}
}
