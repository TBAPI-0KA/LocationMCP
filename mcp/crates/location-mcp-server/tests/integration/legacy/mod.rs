//! The deprecated features through clients of both eras: logging, sampling and roots for
//! 2025-11-25 clients, and none of them for 2026-07-28 ones.

// The legacy features are built on rmcp's deprecated APIs, and so are their tests.
#![allow(deprecated)]

mod logging;
mod roots;
mod sampling;

use std::{
	collections::VecDeque,
	future::{Future, ready},
	sync::{
		Arc, Mutex,
		atomic::{AtomicUsize, Ordering},
	},
};

use location_client::service::LocationService;
use location_mcp_server::{
	LocationMcpServer, batch::Batches, legacy::logging::LOGGER, subscriptions::SubscriptionHub,
};
use rmcp::{
	ClientHandler, ErrorData, RoleClient,
	model::{
		ClientCapabilities, ClientConfig, CreateMessageRequestParams, CreateMessageResult,
		ListRootsResult, LoggingLevel, LoggingMessageNotificationParam, Root,
	},
	service::{MaybeSendFuture, NotificationContext, RequestContext, RunningService},
};

use crate::support::{Era, connect_client, request_states, serve, within};

/// A client that answers sampling and roots as it is told, and records what it is sent.
#[derive(Clone)]
pub struct Recorder {
	config: ClientConfig,
	/// The answers of its model, in order; once they run out, it refuses.
	samples: Arc<Mutex<VecDeque<CreateMessageResult>>>,
	/// The URIs of its roots.
	roots: Arc<Mutex<Vec<String>>>,
	sampled: Arc<AtomicUsize>,
	roots_asked: Arc<AtomicUsize>,
	messages: Arc<Mutex<Vec<LoggingMessageNotificationParam>>>,
}

impl Recorder {
	/// A client of `era` that declares `capabilities`, with no roots and a model that refuses.
	pub fn new(era: Era, capabilities: ClientCapabilities) -> Self {
		let mut config = era.client_config();
		config.capabilities = capabilities;
		Self {
			config,
			samples: Arc::default(),
			roots: Arc::default(),
			sampled: Arc::default(),
			roots_asked: Arc::default(),
			messages: Arc::default(),
		}
	}

	/// The client's model answers `answer` to the next request.
	pub fn answer(&self, answer: CreateMessageResult) {
		self.samples.lock().unwrap().push_back(answer);
	}

	/// The client's roots are `uris` from now on.
	pub fn set_roots(&self, uris: &[String]) {
		*self.roots.lock().unwrap() = uris.to_vec();
	}

	/// How many sampling requests the client received.
	pub fn sampled(&self) -> usize {
		self.sampled.load(Ordering::SeqCst)
	}

	/// How many `roots/list` requests the client received.
	pub fn roots_asked(&self) -> usize {
		self.roots_asked.load(Ordering::SeqCst)
	}

	/// The level and text of each log message received, in order; each names the logger.
	pub fn messages(&self) -> Vec<(LoggingLevel, String)> {
		self.messages
			.lock()
			.unwrap()
			.iter()
			.map(|message| {
				assert_eq!(message.logger.as_deref(), Some(LOGGER));
				let text = message.data.as_str().expect("a text message");
				(message.level, text.to_owned())
			})
			.collect()
	}
}

impl ClientHandler for Recorder {
	fn get_info(&self) -> ClientConfig {
		self.config.clone()
	}

	fn create_message(
		&self,
		_params: CreateMessageRequestParams,
		_context: RequestContext<RoleClient>,
	) -> impl Future<Output = Result<CreateMessageResult, ErrorData>> + MaybeSendFuture + '_ {
		self.sampled.fetch_add(1, Ordering::SeqCst);
		let answer = self.samples.lock().unwrap().pop_front();
		ready(answer.ok_or_else(|| ErrorData::invalid_request("the user refused", None)))
	}

	fn list_roots(
		&self,
		_context: RequestContext<RoleClient>,
	) -> impl Future<Output = Result<ListRootsResult, ErrorData>> + MaybeSendFuture + '_ {
		self.roots_asked.fetch_add(1, Ordering::SeqCst);
		let roots = self.roots.lock().unwrap().iter().map(Root::new).collect();
		ready(Ok(ListRootsResult::new(roots)))
	}

	fn on_logging_message(
		&self,
		params: LoggingMessageNotificationParam,
		_context: NotificationContext<RoleClient>,
	) -> impl Future<Output = ()> + MaybeSendFuture + '_ {
		self.messages.lock().unwrap().push(params);
		ready(())
	}
}

pub type Client = RunningService<RoleClient, Recorder>;

/// `client`, of `era`, connected to a handler on `service`, `hub` and `batches`.
pub async fn connect(
	service: &Arc<dyn LocationService>,
	hub: &Arc<dyn SubscriptionHub>,
	batches: &Batches,
	era: Era,
	client: Recorder,
) -> Client {
	let handler = LocationMcpServer::new("dev", service, hub, batches, &request_states());
	connect_client(serve(handler, 64 * 1024), era, client).await
}

/// One more round trip: the client has handled every notification sent before its answer.
pub async fn settle(client: &Client) {
	within("a round trip", client.list_all_resource_templates())
		.await
		.expect("the templates");
}

/// A client that declares sampling and roots.
pub fn sampling_and_roots() -> ClientCapabilities {
	ClientCapabilities::builder()
		.enable_roots()
		.enable_sampling()
		.build()
}
