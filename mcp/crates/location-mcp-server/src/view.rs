//! The map view: the one UI resource of MCP Apps the server offers, and how tools point at it.

use rmcp::model::{MetaObject, ResourceContents, object};
use serde_json::json;

/// The URI of the map view. The view is not listed: the tools that open it name it.
pub const MAP_VIEW_URI: &str = "ui://location-mcp/map";
/// The id of the MCP Apps extension, which `get_info` declares.
pub const UI_EXTENSION_ID: &str = "io.modelcontextprotocol/ui";
/// The MIME type of an MCP Apps document.
pub const VIEW_MIME_TYPE: &str = "text/html;profile=mcp-app";
/// The one domain the view loads from, as the `csp` of the read declares it: the basemap's tiles.
pub const TILE_DOMAIN: &str = "https://tile.openstreetmap.org";

/// The self-contained document the view's build writes.
const DOCUMENT: &str = include_str!(concat!(
	env!("CARGO_MANIFEST_DIR"),
	"/../../../artifacts/map-view/map.html"
));

/// The contents of a read of [`MAP_VIEW_URI`]: the document, with its `csp` in `_meta.ui`, where
/// the specification gives it precedence over the listing's, since the resource is not listed.
#[must_use]
pub fn contents() -> ResourceContents {
	ResourceContents::text(DOCUMENT, MAP_VIEW_URI)
		.with_mime_type(VIEW_MIME_TYPE)
		.with_meta(meta(
			json!({ "ui": { "csp": { "resourceDomains": [TILE_DOMAIN] } } }),
		))
}

/// The `_meta` of a tool that opens the view.
#[must_use]
pub fn tool_meta() -> MetaObject {
	meta(json!({ "ui": { "resourceUri": MAP_VIEW_URI } }))
}

fn meta(value: serde_json::Value) -> MetaObject {
	MetaObject::from(object(value))
}
