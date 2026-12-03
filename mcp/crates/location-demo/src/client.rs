//! The host's side of the protocol: what it declares, and how it answers the server's requests and
//! shows its notifications.

// rmcp marks sampling, roots and logging deprecated; the host offers them on 2025-11-25 only.
#![allow(deprecated)]

use std::{
	future::{Future, ready},
	path::PathBuf,
	sync::Arc,
};

use clap::ValueEnum;
use rmcp::{
	ClientHandler, ErrorData, RoleClient,
	model::{
		ClientCapabilities, ClientConfig, CreateMessageRequestParams, CreateMessageResult,
		ElicitRequestParams, ElicitResult, ElicitationCapability, ErrorCode,
		FormElicitationCapability, Implementation, ListRootsResult,
		LoggingMessageNotificationParam, ProgressNotificationParam, ProtocolVersion,
		ResourceUpdatedNotificationParam, Root, SamplingMessage,
	},
	service::{MaybeSendFuture, NotificationContext, RequestContext},
};
use url::Url;

use crate::{questions::User, render, terminal::Terminal};

/// The name the host announces, which is also the model name of its sampling replies.
pub const CLIENT_NAME: &str = "location-demo";

/// The error code of a declined sampling request, which the specification uses for a request the
/// user rejected.
pub const DECLINED: ErrorCode = ErrorCode(-1);

/// The protocol era the host connects in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Era {
	/// 2026-07-28, through `server/discover`.
	#[value(name = "2026-07-28")]
	Modern,
	/// 2025-11-25, through the initialize handshake.
	#[value(name = "2025-11-25")]
	Legacy,
}

impl Era {
	#[must_use]
	pub fn protocol_version(self) -> ProtocolVersion {
		match self {
			Self::Modern => ProtocolVersion::V_2026_07_28,
			Self::Legacy => ProtocolVersion::V_2025_11_25,
		}
	}
}

/// The rmcp client handler of the host. It declares the capabilities of its era, has `User`
/// answer forms and sampling requests, answers `roots/list` with its roots, and prints progress,
/// log messages and the resource changes of 2025-11-25 through `Terminal`.
#[derive(Clone)]
pub struct DemoClient {
	era: Era,
	user: Arc<dyn User>,
	terminal: Arc<dyn Terminal>,
	roots: Vec<Root>,
}

impl DemoClient {
	/// A client of `era`. `roots` are the directories it declares on 2025-11-25, each a `file://`
	/// root named after it; they are given canonical, as the configuration loads them.
	#[must_use]
	pub fn new(
		era: Era,
		user: Arc<dyn User>,
		terminal: Arc<dyn Terminal>,
		roots: &[PathBuf],
	) -> Self {
		let roots = roots
			.iter()
			.filter_map(|directory| {
				let uri = Url::from_directory_path(directory).ok()?;
				let name = directory.file_name().map_or_else(
					|| directory.display().to_string(),
					|name| name.to_string_lossy().into_owned(),
				);
				Some(Root::new(uri.to_string()).with_name(name))
			})
			.collect();
		Self {
			era,
			user,
			terminal,
			roots,
		}
	}

	#[must_use]
	pub fn era(&self) -> Era {
		self.era
	}
}

impl ClientHandler for DemoClient {
	fn get_info(&self) -> ClientConfig {
		let elicitation = ElicitationCapability::new().with_form(FormElicitationCapability::new());
		let capabilities = match self.era {
			Era::Modern => ClientCapabilities::builder()
				.enable_elicitation_with(elicitation)
				.enable_tasks()
				.build(),
			// The roots are fixed for the session, so `listChanged` is not declared.
			Era::Legacy => ClientCapabilities::builder()
				.enable_roots()
				.enable_sampling()
				.enable_elicitation_with(elicitation)
				.build(),
		};
		ClientConfig::new(
			capabilities,
			Implementation::new(CLIENT_NAME, env!("CARGO_PKG_VERSION")),
		)
		.with_protocol_version(self.era.protocol_version())
	}

	async fn create_elicitation(
		&self,
		request: ElicitRequestParams,
		_context: RequestContext<RoleClient>,
	) -> Result<ElicitResult, ErrorData> {
		Ok(self.user.elicit(&request).await)
	}

	async fn create_message(
		&self,
		params: CreateMessageRequestParams,
		_context: RequestContext<RoleClient>,
	) -> Result<CreateMessageResult, ErrorData> {
		match self.user.sample(&params).await {
			Some(reply) => Ok(CreateMessageResult::new(
				SamplingMessage::assistant_text(reply),
				CLIENT_NAME.to_owned(),
			)
			.with_stop_reason(CreateMessageResult::STOP_REASON_END_TURN)),
			None => Err(ErrorData::new(
				DECLINED,
				"The user declined to reply.",
				None,
			)),
		}
	}

	fn list_roots(
		&self,
		_context: RequestContext<RoleClient>,
	) -> impl Future<Output = Result<ListRootsResult, ErrorData>> + MaybeSendFuture + '_ {
		ready(Ok(ListRootsResult::new(self.roots.clone())))
	}

	async fn on_progress(
		&self,
		params: ProgressNotificationParam,
		_context: NotificationContext<RoleClient>,
	) {
		self.terminal.print(&render::progress(&params));
	}

	async fn on_logging_message(
		&self,
		params: LoggingMessageNotificationParam,
		_context: NotificationContext<RoleClient>,
	) {
		self.terminal.print(&render::log_message(&params));
	}

	/// On 2025-11-25 only: on 2026-07-28 the changes arrive on the listen stream.
	async fn on_resource_updated(
		&self,
		params: ResourceUpdatedNotificationParam,
		_context: NotificationContext<RoleClient>,
	) {
		self.terminal.print(&render::resource_updated(&params.uri));
	}

	/// On 2025-11-25 only, as [`Self::on_resource_updated`].
	async fn on_resource_list_changed(&self, _context: NotificationContext<RoleClient>) {
		self.terminal.print(render::RESOURCE_LIST_CHANGED);
	}
}
