//! The MCP surface of Location MCP: the handler both transports and the tests serve.

use rmcp::{
	ServerHandler,
	model::{Implementation, ServerCapabilities, ServerConfig},
};

/// Name the server reports to clients of both protocol eras.
pub const SERVER_NAME: &str = "location-mcp";
/// Human-readable title the server reports.
pub const SERVER_TITLE: &str = "Location MCP";
/// Instructions the server hands to clients on connect.
pub const SERVER_INSTRUCTIONS: &str =
	"Location services: coordinate conversion, geodesic measurements and saved places.";

/// MCP handler; one instance per legacy session, or a clone per stateless request.
#[derive(Debug, Clone)]
pub struct LocationMcpServer {
	version: String,
}

impl LocationMcpServer {
	/// `version` is the commit the build records, or `dev`.
	#[must_use]
	pub fn new(version: impl Into<String>) -> Self {
		Self {
			version: version.into(),
		}
	}
}

impl ServerHandler for LocationMcpServer {
	fn get_info(&self) -> ServerConfig {
		ServerConfig::new(ServerCapabilities::default())
			.with_server_info(
				Implementation::new(SERVER_NAME, self.version.clone()).with_title(SERVER_TITLE),
			)
			.with_instructions(SERVER_INSTRUCTIONS)
	}
}
