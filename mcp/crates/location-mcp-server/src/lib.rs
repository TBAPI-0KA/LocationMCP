//! The MCP surface of Location MCP: the handler both transports and the tests serve.

pub mod batch;
pub mod elicitation;
pub mod files;
pub mod legacy;
pub mod prompts;
pub mod resources;
pub mod subscriptions;
pub mod tools;
pub mod view;

use std::{
	fmt,
	future::ready,
	sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
	time::Duration,
};

use location_client::service::LocationService;
use rmcp::{
	ErrorData, Peer, RoleServer, ServerHandler,
	handler::server::{
		prompt::PromptContext,
		router::{prompt::PromptRouter, tool::ToolRouter},
		tool::ToolCallContext,
	},
	model::{
		CacheScope, CallToolRequestParams, CallToolResponse, CancelTaskParams,
		CompleteRequestParams, CompleteResult, DiscoverResult, GetPromptRequestParams,
		GetPromptResponse, GetTaskParams, GetTaskResult, Implementation, InitializeRequestParams,
		InitializeResult, JsonObject, ListPromptsResult, ListResourceTemplatesResult,
		ListResourcesResult, ListToolsResult, PaginatedRequestParams, ProtocolVersion,
		ReadResourceRequestParams, ReadResourceResponse, ReadResourceResult, ServerCapabilities,
		ServerConfig, SetLevelRequestMethod, SubscribeRequestParams, SubscriptionFilter,
		UnsubscribeRequestParams, UpdateTaskParams,
	},
	service::{MaybeSendFuture, NotificationContext, RequestContext, SubscriptionContext},
};

use batch::Batches;
use elicitation::state::RequestStates;
use files::FileAccess;
use legacy::{SessionState, logging::SetLevelParams};
use resources::uri::ResourceUri;
use subscriptions::{SessionId, SubscriptionHub, accepted_filter};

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
- convert_points: many points of one frame into another, as one batch job.
- convert_file: the points of a CSV or GeoJSON file in one of the server's allowed directories, as \
one batch job.

A batch result holds the job and, for at most 100 points, the converted points; the points of any \
completed job are at `location://jobs/{id}/result`. A client that supports the Tasks extension \
gets a task to poll; any other gets the result when the job ends, with progress notifications.

A failed call answers with a short text that names the argument to correct.";

/// How long a 2026-07-28 client may cache a result that changes only with the build: discovery
/// and the tool, prompt and resource template listings.
pub const LISTING_TTL_MS: u64 = 300_000;
/// How long a 2026-07-28 client may cache live data, the resource listing and reads: not at all.
pub const LIVE_TTL_MS: u64 = 0;

/// Whether a request of revision `version` is modern, 2026-07-28 or later; earlier revisions are
/// the legacy era.
pub(crate) fn is_modern(version: Option<&ProtocolVersion>) -> bool {
	version.is_some_and(|version| version.as_str() >= ProtocolVersion::V_2026_07_28.as_str())
}

/// MCP handler; one instance per legacy session, or a clone per stateless request. The clones
/// share what the handler holds, except the legacy session an instance serves and the listen
/// streams it is registering.
#[derive(Clone)]
pub struct LocationMcpServer {
	version: String,
	tools: Arc<ToolRouter<Self>>,
	/// `tools` and `describe_place`, for a legacy client that declared sampling.
	sampling_tools: Arc<ToolRouter<Self>>,
	prompts: Arc<PromptRouter<Self>>,
	service: Arc<dyn LocationService>,
	subscriptions: Arc<dyn SubscriptionHub>,
	/// The coordinate files the path of `convert-file` completes from.
	files: Arc<dyn FileAccess>,
	/// The interval tasks suggest to poll at.
	poll_interval: Duration,
	session: SessionSlot,
	listens: PendingListens,
}

impl LocationMcpServer {
	/// `version` is the commit the build records, or `dev`; `service` is the location service the
	/// tools and resources call; `subscriptions` holds the listeners of change notifications;
	/// `batches` is what the batch tools and tasks need besides the service; `states` seals the
	/// state of the questions the tools ask 2026-07-28 clients.
	#[must_use]
	pub fn new(
		version: impl Into<String>,
		service: &Arc<dyn LocationService>,
		subscriptions: &Arc<dyn SubscriptionHub>,
		batches: &Batches,
		states: &RequestStates,
	) -> Self {
		let tools = tools::geodesy::router(service, states)
			+ tools::places::router(service, states)
			+ tools::batch::router(service, batches, states);
		let sampling_tools = tools.clone() + tools::places::sampling_router(service);
		Self {
			version: version.into(),
			tools: Arc::new(tools),
			sampling_tools: Arc::new(sampling_tools),
			prompts: Arc::new(prompts::router(service)),
			service: Arc::clone(service),
			subscriptions: Arc::clone(subscriptions),
			files: Arc::clone(&batches.files),
			poll_interval: batches.poll_interval,
			session: SessionSlot::default(),
			listens: PendingListens::default(),
		}
	}

	/// The legacy session this instance serves, registered with the hub on first use.
	fn session(&self, peer: &Peer<RoleServer>) -> SessionId {
		self.session
			.0
			.get_or_init(|| SessionRegistration {
				id: self.subscriptions.open_session(
					Arc::new(peer.clone()),
					SessionState::new(Arc::new(peer.clone())),
				),
				hub: Arc::clone(&self.subscriptions),
			})
			.id
	}

	/// What the legacy session of a request of an earlier revision keeps for the deprecated
	/// features; `None` for a 2026-07-28 request, which none of them reaches.
	fn legacy_session(&self, context: &RequestContext<RoleServer>) -> Option<SessionState> {
		if is_modern(context.protocol_version().as_ref()) {
			return None;
		}
		self.subscriptions
			.session_state(self.session(&context.peer))
	}

	/// The tools the client of `context` is offered: `describe_place` too, for a legacy client
	/// that declared sampling.
	fn tools_for(&self, context: &RequestContext<RoleServer>) -> &ToolRouter<Self> {
		if legacy::sampling::offered(context) {
			&self.sampling_tools
		} else {
			&self.tools
		}
	}
}

impl fmt::Debug for LocationMcpServer {
	fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
		formatter
			.debug_struct("LocationMcpServer")
			.field("version", &self.version)
			.field("tools", &self.tools)
			.finish_non_exhaustive()
	}
}

/// The legacy session a handler instance serves. rmcp keeps one instance per session, and each
/// clone serves another session or a stateless request, so a clone starts without one.
#[derive(Default)]
struct SessionSlot(OnceLock<SessionRegistration>);

impl Clone for SessionSlot {
	fn clone(&self) -> Self {
		Self::default()
	}
}

/// A session in the hub. It leaves the hub when the instance that registered it is dropped, which
/// rmcp does when the session ends.
struct SessionRegistration {
	id: SessionId,
	hub: Arc<dyn SubscriptionHub>,
}

impl Drop for SessionRegistration {
	fn drop(&mut self) {
		self.hub.close_session(self.id);
	}
}

/// The `subscriptions/listen` requests an instance accepted and has not registered yet, as the
/// hub's positions at their acceptance. rmcp acknowledges a stream between
/// `accepted_subscription_filter` and `listen`, and gives the two nothing to pair them by, so a
/// registering stream replays from the oldest position and retires the newest: whichever stream
/// registers first, each one still waiting keeps a position no later than its own acceptance. A
/// clone starts with none, as each clone serves other requests.
#[derive(Default)]
struct PendingListens(Mutex<Vec<u64>>);

impl Clone for PendingListens {
	fn clone(&self) -> Self {
		Self::default()
	}
}

impl PendingListens {
	fn accept(&self, position: u64) {
		self.positions().push(position);
	}

	/// The position a registering stream replays from; `None` without an acceptance.
	fn register(&self) -> Option<u64> {
		let mut positions = self.positions();
		let oldest = positions.iter().copied().min()?;
		let newest = positions
			.iter()
			.enumerate()
			.max_by_key(|(_, position)| **position)
			.map(|(index, _)| index)?;
		positions.swap_remove(newest);
		Some(oldest)
	}

	fn positions(&self) -> MutexGuard<'_, Vec<u64>> {
		self.0.lock().unwrap_or_else(PoisonError::into_inner)
	}
}

impl ServerHandler for LocationMcpServer {
	/// The capabilities of both eras: `discover` takes `logging` out for 2026-07-28 clients.
	fn get_info(&self) -> ServerConfig {
		let mut capabilities = ServerCapabilities::builder()
			.enable_completions()
			.enable_prompts()
			.enable_resources()
			.enable_resources_subscribe()
			.enable_resources_list_changed()
			.enable_tools()
			.enable_tasks()
			.build();
		capabilities.logging = Some(JsonObject::new());
		capabilities
			.extensions
			.get_or_insert_default()
			.insert(view::UI_EXTENSION_ID.to_owned(), JsonObject::new());
		ServerConfig::new(capabilities)
			.with_server_info(
				Implementation::new(SERVER_NAME, self.version.clone()).with_title(SERVER_TITLE),
			)
			.with_instructions(SERVER_INSTRUCTIONS)
	}

	/// The default handshake, plus the registration of the session, so that it receives list
	/// changes from the start.
	fn initialize(
		&self,
		request: InitializeRequestParams,
		context: RequestContext<RoleServer>,
	) -> impl Future<Output = Result<InitializeResult, ErrorData>> + MaybeSendFuture + '_ {
		context.peer.set_peer_info(request.clone());
		self.session(&context.peer);
		ready(self.negotiate_initialize(&request))
	}

	/// The capabilities without `logging`, which only legacy clients are offered.
	fn discover(
		&self,
		_context: RequestContext<RoleServer>,
	) -> impl Future<Output = Result<DiscoverResult, ErrorData>> + MaybeSendFuture + '_ {
		let mut info = self.get_info();
		info.capabilities.logging = None;
		let result =
			DiscoverResult::from_server_info(self.supported_protocol_versions().into_owned(), info);
		ready(Ok(result
			.with_ttl_ms(LISTING_TTL_MS)
			.with_cache_scope(CacheScope::Public)))
	}

	/// Sets the log level of the legacy session; 2026-07-28 clients are offered no logging.
	fn set_level(
		&self,
		request: SetLevelParams,
		context: RequestContext<RoleServer>,
	) -> impl Future<Output = Result<(), ErrorData>> + MaybeSendFuture + '_ {
		if is_modern(context.protocol_version().as_ref()) {
			return ready(Err(ErrorData::method_not_found::<SetLevelRequestMethod>()));
		}
		if let Some(session) = self.legacy_session(&context) {
			session.log.set_level(&request);
		}
		ready(Ok(()))
	}

	/// The roots the legacy session's client declared are asked again on their next use.
	fn on_roots_list_changed(
		&self,
		_context: NotificationContext<RoleServer>,
	) -> impl Future<Output = ()> + MaybeSendFuture + '_ {
		let state = self
			.session
			.0
			.get()
			.and_then(|registration| self.subscriptions.session_state(registration.id));
		if let Some(state) = state {
			state.roots.forget();
		}
		ready(())
	}

	fn list_tools(
		&self,
		_request: Option<PaginatedRequestParams>,
		context: RequestContext<RoleServer>,
	) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + MaybeSendFuture + '_ {
		// Legacy clients get neither hint: rmcp strips them from results to earlier revisions.
		ready(Ok(ListToolsResult::with_all_items(
			self.tools_for(&context).list_all(),
		)
		.with_ttl_ms(LISTING_TTL_MS)
		.with_cache_scope(CacheScope::Public)))
	}

	/// A legacy call is logged to its session, and its tools find the session's state in its
	/// context.
	async fn call_tool(
		&self,
		request: CallToolRequestParams,
		mut context: RequestContext<RoleServer>,
	) -> Result<CallToolResponse, ErrorData> {
		if let Some(session) = self.legacy_session(&context) {
			session
				.log
				.tool_called(&request.name, request.arguments.as_ref())
				.await;
			context.extensions.insert(session);
		}
		self.tools_for(&context)
			.call(ToolCallContext::new(self, request, context))
			.await
	}

	fn list_prompts(
		&self,
		_request: Option<PaginatedRequestParams>,
		_context: RequestContext<RoleServer>,
	) -> impl Future<Output = Result<ListPromptsResult, ErrorData>> + MaybeSendFuture + '_ {
		ready(Ok(ListPromptsResult::with_all_items(
			self.prompts.list_all(),
		)
		.with_ttl_ms(LISTING_TTL_MS)
		.with_cache_scope(CacheScope::Public)))
	}

	async fn get_prompt(
		&self,
		request: GetPromptRequestParams,
		context: RequestContext<RoleServer>,
	) -> Result<GetPromptResponse, ErrorData> {
		self.prompts
			.get_prompt(PromptContext::new(
				self,
				request.name,
				request.arguments,
				context,
			))
			.await
	}

	/// The task is the job: its state comes from the service on every read.
	async fn get_task(
		&self,
		request: GetTaskParams,
		_context: RequestContext<RoleServer>,
	) -> Result<GetTaskResult, ErrorData> {
		batch::task::get(self.service.as_ref(), &request.task_id, self.poll_interval).await
	}

	/// The batch tasks never ask for input, so there is nothing to update.
	async fn update_task(
		&self,
		request: UpdateTaskParams,
		_context: RequestContext<RoleServer>,
	) -> Result<(), ErrorData> {
		batch::task::update(self.service.as_ref(), &request.task_id).await
	}

	async fn cancel_task(
		&self,
		request: CancelTaskParams,
		_context: RequestContext<RoleServer>,
	) -> Result<(), ErrorData> {
		batch::task::cancel(self.service.as_ref(), &request.task_id).await
	}

	async fn list_resources(
		&self,
		request: Option<PaginatedRequestParams>,
		_context: RequestContext<RoleServer>,
	) -> Result<ListResourcesResult, ErrorData> {
		let cursor = request.and_then(|request| request.cursor);
		let page = resources::list(self.service.as_ref(), cursor).await?;
		Ok(page
			.with_ttl_ms(LIVE_TTL_MS)
			.with_cache_scope(CacheScope::Public))
	}

	fn list_resource_templates(
		&self,
		_request: Option<PaginatedRequestParams>,
		_context: RequestContext<RoleServer>,
	) -> impl Future<Output = Result<ListResourceTemplatesResult, ErrorData>> + MaybeSendFuture + '_
	{
		ready(Ok(ListResourceTemplatesResult::with_all_items(
			resources::templates(),
		)
		.with_ttl_ms(LISTING_TTL_MS)
		.with_cache_scope(CacheScope::Public)))
	}

	async fn read_resource(
		&self,
		request: ReadResourceRequestParams,
		_context: RequestContext<RoleServer>,
	) -> Result<ReadResourceResponse, ErrorData> {
		if request.uri == view::MAP_VIEW_URI {
			return Ok(ReadResourceResult::new(vec![view::contents()])
				.with_ttl_ms(LISTING_TTL_MS)
				.with_cache_scope(CacheScope::Public)
				.into());
		}
		let result = resources::read(self.service.as_ref(), &request.uri).await?;
		Ok(result
			.with_ttl_ms(LIVE_TTL_MS)
			.with_cache_scope(CacheScope::Public)
			.into())
	}

	async fn complete(
		&self,
		request: CompleteRequestParams,
		_context: RequestContext<RoleServer>,
	) -> Result<CompleteResult, ErrorData> {
		let Some(prompt) = request.r#ref.as_prompt_name() else {
			return resources::completion::complete(self.service.as_ref(), &request).await;
		};
		prompts::completion::complete(
			self.service.as_ref(),
			self.files.as_ref(),
			prompt,
			&request.argument,
		)
		.await
	}

	/// Also notes the hub's position, before rmcp acknowledges the stream.
	fn accepted_subscription_filter(
		&self,
		requested: &SubscriptionFilter,
	) -> Option<SubscriptionFilter> {
		self.listens.accept(self.subscriptions.position());
		Some(accepted_filter(requested))
	}

	/// Registers the stream from the position noted at its acceptance, so that it misses nothing
	/// the hub sent while rmcp acknowledged it, and holds it until the client cancels it or leaves,
	/// or the hub drops it after a failed or late delivery; returning ends it with the
	/// `subscriptions/listen` result.
	async fn listen(&self, context: SubscriptionContext) -> Result<(), ErrorData> {
		let since = self
			.listens
			.register()
			.unwrap_or_else(|| self.subscriptions.position());
		let listening = self.subscriptions.add_listener(
			Arc::new(context.sink().clone()),
			context.accepted(),
			since,
		);
		tokio::select! {
			() = context.cancelled() => {}
			() = listening.evicted.cancelled() => {}
		}
		self.subscriptions.remove_listener(listening.id);
		Ok(())
	}

	/// Honors the same URIs as `subscriptions/listen`: those that match a template.
	fn subscribe(
		&self,
		request: SubscribeRequestParams,
		context: RequestContext<RoleServer>,
	) -> impl Future<Output = Result<(), ErrorData>> + MaybeSendFuture + '_ {
		if request.uri.parse::<ResourceUri>().is_err() {
			return ready(Err(resources::not_a_resource(&request.uri)));
		}
		let session = self.session(&context.peer);
		self.subscriptions.subscribe(session, &request.uri);
		ready(Ok(()))
	}

	fn unsubscribe(
		&self,
		request: UnsubscribeRequestParams,
		context: RequestContext<RoleServer>,
	) -> impl Future<Output = Result<(), ErrorData>> + MaybeSendFuture + '_ {
		let session = self.session(&context.peer);
		self.subscriptions.unsubscribe(session, &request.uri);
		ready(Ok(()))
	}
}
