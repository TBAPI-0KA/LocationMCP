//! Questions to the user through clients of both eras: the ENU origin and the confirmation of a
//! deletion, and the fallbacks for clients that cannot be asked.

mod legacy;
mod modern;

use std::{
	collections::VecDeque,
	future::{Future, ready},
	sync::{Arc, Mutex},
};

use location_client::{
	conversions::{BatchConversionRequest, ConversionResult, ConvertedPoint},
	coordinates::{EnuPoint, LlhPoint},
	jobs::{Job, JobStatus},
	places::Place,
	service::{LocationService, MockLocationService},
};
use location_mcp_server::{
	LocationMcpServer,
	batch::Batches,
	elicitation::state::RequestStates,
	subscriptions::{SubscriptionHub, hub::InMemorySubscriptionHub},
};
use rmcp::{
	ClientHandler, ErrorData, RoleClient,
	model::{
		ClientCapabilities, ClientConfig, ElicitRequestParams, ElicitResult, ElicitationAction,
		ElicitationCapability, UrlElicitationCapability,
	},
	service::{MaybeSendFuture, RequestContext, RunningService},
};
use serde_json::{Value, json};

use crate::support::{Era, connect_client, request_states, serve, unused_batches};

const ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";

const ORIGIN: LlhPoint = LlhPoint {
	latitude: 48.8584,
	longitude: 2.2945,
	height: 0.0,
};

const OFFSETS: EnuPoint = EnuPoint {
	east: 3200.0,
	north: 2400.0,
	up: -1.2,
};

/// A client that answers each question with the next of its answers, and records the questions.
#[derive(Clone)]
pub struct Answering {
	config: ClientConfig,
	answers: Arc<Mutex<VecDeque<ElicitResult>>>,
	asked: Arc<Mutex<Vec<ElicitRequestParams>>>,
}

impl Answering {
	/// A client of `era` that declares `capabilities` and answers with `answers`, in order.
	pub fn new(
		era: Era,
		capabilities: ClientCapabilities,
		answers: impl IntoIterator<Item = ElicitResult>,
	) -> Self {
		let mut config = era.client_config();
		config.capabilities = capabilities;
		Self {
			config,
			answers: Arc::new(Mutex::new(answers.into_iter().collect())),
			asked: Arc::new(Mutex::new(Vec::new())),
		}
	}

	/// The questions the client was asked, in order.
	pub fn asked(&self) -> Vec<ElicitRequestParams> {
		self.asked.lock().unwrap().clone()
	}
}

impl ClientHandler for Answering {
	fn get_info(&self) -> ClientConfig {
		self.config.clone()
	}

	fn create_elicitation(
		&self,
		request: ElicitRequestParams,
		_context: RequestContext<RoleClient>,
	) -> impl Future<Output = Result<ElicitResult, ErrorData>> + MaybeSendFuture + '_ {
		self.asked.lock().unwrap().push(request);
		let answer = self.answers.lock().unwrap().pop_front();
		ready(answer.ok_or_else(|| ErrorData::internal_error("no answer left", None)))
	}
}

pub type Client = RunningService<RoleClient, Answering>;

/// `client`, connected to a handler on `service`, `batches` and `states`.
pub async fn connect_with(
	service: Arc<dyn LocationService>,
	batches: &Batches,
	states: &RequestStates,
	era: Era,
	client: Answering,
) -> Client {
	let hub: Arc<dyn SubscriptionHub> = Arc::new(InMemorySubscriptionHub::default());
	let io = serve(
		LocationMcpServer::new("dev", &service, &hub, batches, states),
		64 * 1024,
	);
	connect_client(io, era, client).await
}

/// `client`, connected to a handler on `service` whose batch tools are not used.
pub async fn connect(service: Arc<dyn LocationService>, era: Era, client: Answering) -> Client {
	connect_with(service, &unused_batches(), &request_states(), era, client).await
}

/// A client that declares elicitation without a mode, which means form mode.
pub fn form_elicitation() -> ClientCapabilities {
	ClientCapabilities::builder().enable_elicitation().build()
}

/// The clients that cannot be asked: one that declares no elicitation, and one that declares URL
/// mode only.
pub fn without_form_elicitation() -> [ClientCapabilities; 2] {
	let url_only = ElicitationCapability::new().with_url(UrlElicitationCapability::new());
	[
		ClientCapabilities::default(),
		ClientCapabilities::builder()
			.enable_elicitation_with(url_only)
			.build(),
	]
}

pub fn accepted(content: Value) -> ElicitResult {
	ElicitResult::new(ElicitationAction::Accept).with_content(content)
}

pub fn answer(action: ElicitationAction) -> ElicitResult {
	ElicitResult::new(action)
}

pub fn origin() -> Value {
	json!({ "latitude": ORIGIN.latitude, "longitude": ORIGIN.longitude })
}

/// The arguments of an ENU conversion without origin.
pub fn to_enu() -> Value {
	json!({ "from": "llh", "to": "enu", "point": { "latitude": 48.8606, "longitude": 2.3376 } })
}

/// A service that converts once, relative to [`ORIGIN`].
pub fn converting() -> Arc<dyn LocationService> {
	let mut service = MockLocationService::new();
	service
		.expect_convert()
		.withf(|request| request.origin == Some(ORIGIN))
		.times(1)
		.returning(|_| {
			Ok(ConversionResult {
				point: ConvertedPoint::Enu(OFFSETS),
			})
		});
	Arc::new(service)
}

pub fn eiffel_tower() -> Place {
	Place {
		id: ID.to_owned(),
		name: "Eiffel Tower".to_owned(),
		description: None,
		latitude: 48.8584,
		longitude: 2.2945,
		height: 0.0,
		tags: vec!["landmark".to_owned()],
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:53.589Z".to_owned(),
	}
}

/// A service that holds the Eiffel Tower and counts its deletions.
pub fn holding_the_tower() -> (Arc<dyn LocationService>, Arc<Mutex<usize>>) {
	let deletions = Arc::new(Mutex::new(0));
	let mut service = MockLocationService::new();
	service
		.expect_get_place()
		.withf(|id| id == ID)
		.returning(|_| Ok(eiffel_tower()));
	let counted = Arc::clone(&deletions);
	service
		.expect_delete_place()
		.withf(|id| id == ID)
		.returning(move |_| {
			*counted.lock().unwrap() += 1;
			Ok(())
		});
	(Arc::new(service), deletions)
}

/// The structured content of `delete_place`.
pub fn deletion(deleted: bool) -> Value {
	json!({ "deleted": deleted, "place": eiffel_tower() })
}

/// The message of a form-mode question.
pub fn message(request: &ElicitRequestParams) -> &str {
	match request {
		ElicitRequestParams::FormElicitationParams { message, .. } => message,
		other => panic!("a form: {other:?}"),
	}
}

/// The job of `request` in `status`, of more than 100 points, so a completed one's points are not
/// read with its result.
pub fn job(request: &BatchConversionRequest, status: JobStatus) -> Job {
	Job {
		id: "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91".to_owned(),
		status,
		from: request.points.frame(),
		to: request.to,
		origin: request.origin,
		total: 101,
		processed: 0,
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:54.000Z".to_owned(),
		started_at: None,
		finished_at: None,
		error: None,
	}
}
