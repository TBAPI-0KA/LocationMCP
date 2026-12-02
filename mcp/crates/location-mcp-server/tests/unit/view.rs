//! The map view's read contents and the tools' metadata.

use location_mcp_server::view::{MAP_VIEW_URI, TILE_DOMAIN, contents, tool_meta};
use rmcp::model::ResourceContents;
use serde_json::{Value, json};

#[test]
fn the_read_contents_are_the_document_with_its_type_and_csp() {
	let ResourceContents::TextResourceContents {
		uri,
		mime_type,
		text,
		meta,
	} = contents()
	else {
		panic!("expected text contents");
	};
	assert_eq!(uri, MAP_VIEW_URI);
	assert_eq!(mime_type.as_deref(), Some("text/html;profile=mcp-app"));
	assert!(text.starts_with("<!DOCTYPE html>"));
	assert!(text.contains("https://tile.openstreetmap.org/"));
	assert_eq!(
		Value::Object(meta.expect("metadata").0),
		json!({ "ui": { "csp": { "resourceDomains": [TILE_DOMAIN] } } })
	);
}

#[test]
fn the_tool_metadata_names_the_view() {
	assert_eq!(
		Value::Object(tool_meta().0),
		json!({ "ui": { "resourceUri": "ui://location-mcp/map" } })
	);
}
