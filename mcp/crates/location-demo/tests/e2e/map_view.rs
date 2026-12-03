//! The map view's resource, and the metadata of the tools that open it.

use location_demo::connection::Connection;
use rmcp::model::ResourceContents;
use serde_json::json;

use crate::support::Host;

const MAP: &str = "ui://location-mcp/map";

/// The tools that draw places on the map.
const PLACE_TOOLS: [&str; 5] = [
	"list_places",
	"find_nearby_places",
	"create_place",
	"update_place",
	"delete_place",
];

targets!(scenario: stdio_2026_07_28, stdio_2025_11_25, http_2026_07_28, http_2025_11_25);

async fn scenario(host: &Host) {
	let read = host.run(&format!("read {MAP}")).await.succeeded();
	let [document] = read.own()[..] else {
		panic!("one document, not:\n{}", read.text());
	};
	assert!(
		document.starts_with("text/html;profile=mcp-app, "),
		"{document}"
	);

	let result = host
		.connection
		.read_resource(MAP)
		.await
		.expect("the map view");
	let [
		ResourceContents::TextResourceContents {
			uri,
			mime_type,
			text,
			..
		},
	] = result.contents.as_slice()
	else {
		panic!("one text content, not {:?}", result.contents);
	};
	assert_eq!(uri, MAP);
	assert_eq!(mime_type.as_deref(), Some("text/html;profile=mcp-app"));
	assert!(
		text.starts_with("<!DOCTYPE html>"),
		"a document of {} bytes",
		text.len()
	);

	let tools = host.connection.list_tools().await.expect("the tools");
	for name in PLACE_TOOLS {
		let tool = tools
			.iter()
			.find(|tool| tool.name == name)
			.unwrap_or_else(|| panic!("no tool {name}"));
		let resource = tool
			.meta
			.as_ref()
			.and_then(|meta| meta.get("ui"))
			.and_then(|ui| ui.get("resourceUri"));
		assert_eq!(resource, Some(&json!(MAP)), "{name}");
	}
}
