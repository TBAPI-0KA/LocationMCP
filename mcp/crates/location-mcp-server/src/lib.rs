//! The MCP surface of Location MCP: the handler both transports and the tests serve.

pub mod tools;

use std::{future::ready, sync::Arc};

use location_client::service::LocationService;
use rmcp::{
	ErrorData, RoleServer, ServerHandler,
	handler::server::{router::tool::ToolRouter, tool::ToolCallContext},
	model::{
		CacheScope, CallToolRequestParams, CallToolResponse, DiscoverResult, Implementation,
		ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
	},
	service::{MaybeSendFuture, RequestContext},
};

/// Name the server reports to clients of both protocol eras.
pub const SERVER_NAME: &str = "location-mcp";
/// Human-readable title the server reports.
pub const SERVER_TITLE: &str = "Location MCP";
/// Instructions the server hands to clients on connect, the same in both eras.
pub const SERVER_INSTRUCTIONS: &str = "\
Location services on the WGS 84 datum: coordinate conversion, geodesic measurements and saved places.

Conventions: latitude and longitude in decimal degrees, latitude in [-90, 90] and longitude in \
[-180, 180]; heights, distances and lengths in meters, heights above the ellipsoid and 0 when \
omitted; areas in square meters; azimuths in degrees clockwise from true north, in [0, 360). \
Frames: `llh` (latitude, longitude, height), `ecef` (Earth-centered, Earth-fixed x, y, z) and \
`enu` (east, north, up in the local tangent plane of an origin, an LLH point that every \
conversion from or to `enu` needs).

Which tool to use:
- convert_coordinates: one point from one frame into another.
- measure_distance: the distance between two points, by default along the geodesic on the \
ellipsoid, or by `haversine` on the mean sphere or the straight `chord`, with azimuths where the \
method defines them.
- find_destination: the point reached from an origin, traveling a distance along an azimuth.
- measure_area: the area and perimeter of a polygon of at least three vertices.
- list_places: the saved places, a page at a time; pass `nextCursor` back as `cursor` for the \
next page.
- find_nearby_places: the saved places within a radius of a point, nearest first.
- create_place, update_place and delete_place: save, change and remove a place. Place names are \
unique regardless of case; ids come from the other place tools.

A failed call answers with a short text that names the argument to correct.";

/// How long a 2026-07-28 client may cache a result that changes only with the build: discovery
/// and the tool listing.
pub const LISTING_TTL_MS: u64 = 300_000;

/// MCP handler; one instance per legacy session, or a clone per stateless request. The clones
/// share what the handler holds.
#[derive(Debug, Clone)]
pub struct LocationMcpServer {
	version: String,
	tools: Arc<ToolRouter<Self>>,
}

impl LocationMcpServer {
	/// `version` is the commit the build records, or `dev`; `service` is the location service the
	/// tools call.
	#[must_use]
	pub fn new(version: impl Into<String>, service: &Arc<dyn LocationService>) -> Self {
		Self {
			version: version.into(),
			tools: Arc::new(tools::geodesy::router(service) + tools::places::router(service)),
		}
	}
}

impl ServerHandler for LocationMcpServer {
	fn get_info(&self) -> ServerConfig {
		ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
			.with_server_info(
				Implementation::new(SERVER_NAME, self.version.clone()).with_title(SERVER_TITLE),
			)
			.with_instructions(SERVER_INSTRUCTIONS)
	}

	fn discover(
		&self,
		_context: RequestContext<RoleServer>,
	) -> impl Future<Output = Result<DiscoverResult, ErrorData>> + MaybeSendFuture + '_ {
		let result = DiscoverResult::from_server_info(
			self.supported_protocol_versions().into_owned(),
			self.get_info(),
		);
		ready(Ok(result
			.with_ttl_ms(LISTING_TTL_MS)
			.with_cache_scope(CacheScope::Public)))
	}

	fn list_tools(
		&self,
		_request: Option<PaginatedRequestParams>,
		_context: RequestContext<RoleServer>,
	) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + MaybeSendFuture + '_ {
		// Legacy clients get neither hint: rmcp strips them from results to earlier revisions.
		ready(Ok(ListToolsResult::with_all_items(self.tools.list_all())
			.with_ttl_ms(LISTING_TTL_MS)
			.with_cache_scope(CacheScope::Public)))
	}

	async fn call_tool(
		&self,
		request: CallToolRequestParams,
		context: RequestContext<RoleServer>,
	) -> Result<CallToolResponse, ErrorData> {
		self.tools
			.call(ToolCallContext::new(self, request, context))
			.await
	}
}
