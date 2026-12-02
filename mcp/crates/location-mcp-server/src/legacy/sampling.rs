//! Sampling: `describe_place` asks the client's model for one sentence about a place.

use std::sync::Arc;

use futures::future::BoxFuture;
use location_client::{
	places::{Place, PlacePatch},
	service::LocationService,
};
use rmcp::{
	Peer, RoleServer,
	model::{
		CreateMessageRequestParams, CreateMessageResult, SamplingMessage,
		SamplingMessageContentBlock,
	},
	service::RequestContext,
};
use schemars::JsonSchema;
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

use crate::{
	elicitation::questioner::Unanswered,
	is_modern,
	tools::errors::{Subject, ToolFailure},
};

/// What the client's model is asked to do with the place it is given.
pub const SYSTEM_PROMPT: &str = "You write gazetteer entries. The user gives a saved place as \
	JSON. Answer with one factual sentence about the place, as a gazetteer would describe it, and \
	nothing else.";
/// The most tokens the model may answer with; one sentence needs far fewer.
pub const MAX_TOKENS: u32 = 200;
/// The answer when the client refuses the request or fails.
pub const REFUSED: &str = "The client refused or failed to ask its model; the place keeps its \
	description.";
/// The answer when the model's answer holds no text.
pub const NO_TEXT: &str = "The client's model answered without text; the place keeps its \
	description.";
/// The answer when the client cancels the call while its model is asked.
pub const CANCELLED: &str = "The call was cancelled; the place keeps its description.";

/// Asks the client's model, on revisions before 2026-07-28: a `sampling/createMessage` request.
///
/// The method returns an owned future rather than being `async`, so that a test double can stand
/// for a client that never answers.
#[cfg_attr(feature = "mocks", mockall::automock)]
pub trait Sampler: Send + Sync {
	/// Sends `request`; the future ends with the model's answer, or with [`Unanswered`] when the
	/// client refuses, answers with an error or the connection closes.
	fn sample(
		&self,
		request: CreateMessageRequestParams,
	) -> BoxFuture<'static, Result<CreateMessageResult, Unanswered>>;
}

/// The session's peer, which rmcp lets send requests to clients of earlier revisions only.
impl Sampler for Peer<RoleServer> {
	fn sample(
		&self,
		request: CreateMessageRequestParams,
	) -> BoxFuture<'static, Result<CreateMessageResult, Unanswered>> {
		let peer = self.clone();
		Box::pin(async move { peer.create_message(request).await.map_err(|_| Unanswered) })
	}
}

/// Whether the client of `context` is offered `describe_place`: a client of a revision before
/// 2026-07-28 that declared `sampling`.
#[must_use]
pub fn offered(context: &RequestContext<RoleServer>) -> bool {
	!is_modern(context.protocol_version().as_ref())
		&& context
			.client_capabilities()
			.is_some_and(|capabilities| capabilities.sampling.is_some())
}

/// The arguments of `describe_place`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DescribePlaceArguments {
	/// The id of the place to describe.
	id: String,
}

/// `describe_place`: the place with a description its client's model wrote. The place is read
/// first, so that an unknown id is named without a request; then `sampler` asks the model, and the
/// trimmed text of its answer becomes the description, as `update_place` would set it.
///
/// # Errors
/// When no place has the id, the client refuses or fails, the answer holds no text, `cancelled`
/// fires first, or the service fails or rejects the text; nothing is stored then.
pub async fn describe_place(
	service: Arc<dyn LocationService>,
	sampler: Arc<dyn Sampler>,
	cancelled: CancellationToken,
	arguments: DescribePlaceArguments,
) -> Result<Place, ToolFailure> {
	let id = arguments.id.as_str();
	let fail = |error| {
		let subject = Subject {
			id: Some(id),
			..Subject::default()
		};
		ToolFailure::service(&error, subject)
	};
	let place = service.get_place(id).await.map_err(fail)?;
	let answer = tokio::select! {
		answer = sampler.sample(request(&place)) => answer.map_err(|_| ToolFailure::new(REFUSED))?,
		() = cancelled.cancelled() => return Err(ToolFailure::new(CANCELLED)),
	};
	let description = text(&answer).ok_or_else(|| ToolFailure::new(NO_TEXT))?;
	let patch = PlacePatch {
		description: Some(Some(description)),
		..PlacePatch::default()
	};
	service.update_place(id, &patch).await.map_err(fail)
}

/// The request for `place`: the system prompt, one user message holding the place as JSON, and
/// the token limit.
fn request(place: &Place) -> CreateMessageRequestParams {
	let place = serde_json::to_string(place).expect("a place serializes to JSON");
	CreateMessageRequestParams::new(vec![SamplingMessage::user_text(place)], MAX_TOKENS)
		.with_system_prompt(SYSTEM_PROMPT)
}

/// The text blocks of `answer`, trimmed; `None` when that leaves nothing.
fn text(answer: &CreateMessageResult) -> Option<String> {
	let blocks: Vec<&str> = answer
		.message
		.content
		.iter()
		.filter_map(SamplingMessageContentBlock::as_text)
		.map(|block| block.text.as_str())
		.collect();
	let text = blocks.join(" ");
	let text = text.trim();
	(!text.is_empty()).then(|| text.to_owned())
}
