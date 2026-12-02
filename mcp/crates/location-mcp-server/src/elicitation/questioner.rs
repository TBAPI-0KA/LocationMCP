//! The questioner: the one place that knows how each protocol era asks the user.

use std::sync::Arc;

use futures::future::BoxFuture;
use rmcp::{
	Peer, RoleServer,
	model::{
		ClientCapabilities, ElicitRequest, ElicitRequestParams, ElicitResult, ElicitationAction,
		InputRequest, InputRequiredResult, InputResponses, JsonObject, ProtocolVersion,
	},
	service::RequestContext,
};
use serde_json::Value;
use tokio_util::sync::CancellationToken;

use super::{forms::Question, state::RequestStates};
use crate::is_modern;

/// Asks the user during a call, on revisions before 2026-07-28: an `elicitation/create` request
/// to the client.
///
/// The method returns an owned future rather than being `async`, so that a test double can stand
/// for a client that never answers.
#[cfg_attr(feature = "mocks", mockall::automock)]
pub trait ClientAsker: Send + Sync {
	/// Sends `request` to the client; the future ends with the client's answer, or with
	/// [`Unanswered`] when the client answers with an error or the connection closes.
	fn ask(
		&self,
		request: ElicitRequestParams,
	) -> BoxFuture<'static, Result<ElicitResult, Unanswered>>;
}

/// A question the client did not answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the client did not answer the question")]
pub struct Unanswered;

/// The session's peer, which rmcp lets send requests to clients of earlier revisions only.
impl ClientAsker for Peer<RoleServer> {
	fn ask(
		&self,
		request: ElicitRequestParams,
	) -> BoxFuture<'static, Result<ElicitResult, Unanswered>> {
		let peer = self.clone();
		Box::pin(async move {
			peer.create_elicitation(request)
				.await
				.map_err(|_| Unanswered)
		})
	}
}

/// How a question ends within its call.
#[derive(Debug)]
pub enum Asked {
	/// The user accepted the form, with its content.
	Accepted(Option<Value>),
	/// The user declined.
	Declined,
	/// The user canceled the question, the client canceled the call, or the request failed.
	Canceled,
	/// The call answers with this result; the client answers by retrying the call.
	InputRequired(InputRequiredResult),
	/// The client cannot be asked: it declares no form elicitation.
	Unsupported,
}

/// The call a question is asked within.
pub struct Call {
	/// The tool called; a sealed state is bound to it.
	pub tool: &'static str,
	/// The arguments as the client sent them; a sealed state is bound to them.
	pub arguments: JsonObject,
	/// The revision of the request.
	pub protocol_version: Option<ProtocolVersion>,
	/// What the client declares.
	pub capabilities: Option<ClientCapabilities>,
	/// The `requestState` a retry echoes.
	pub request_state: Option<String>,
	/// The `inputResponses` a retry carries.
	pub input_responses: InputResponses,
	/// Asks during the call, on revisions before 2026-07-28.
	pub asker: Arc<dyn ClientAsker>,
	/// Fires when the client cancels the call.
	pub cancelled: CancellationToken,
}

impl Call {
	/// The call of `tool` with `arguments` that `context` serves, with the `requestState` and
	/// `inputResponses` a retry carries.
	#[must_use]
	pub fn new(
		tool: &'static str,
		arguments: JsonObject,
		context: &RequestContext<RoleServer>,
		request_state: Option<String>,
		input_responses: Option<InputResponses>,
	) -> Self {
		Self {
			tool,
			arguments,
			protocol_version: context.protocol_version(),
			capabilities: context.client_capabilities(),
			request_state,
			input_responses: input_responses.unwrap_or_default(),
			asker: Arc::new(context.peer.clone()),
			cancelled: context.ct.clone(),
		}
	}
}

/// Asks the questions of one call in the way of its protocol era.
pub struct Questioner {
	states: RequestStates,
	call: Call,
}

impl Questioner {
	/// The questioner of `call`, sealing and opening states with `states`.
	#[must_use]
	pub fn new(states: &RequestStates, call: Call) -> Self {
		Self {
			states: states.clone(),
			call,
		}
	}

	/// Asks `question`, if the client declares form elicitation.
	///
	/// On 2026-07-28 the answer is the one a retry carries under the question's key, read only
	/// when the retry's state opens for this question, tool and arguments; without such an
	/// answer the call answers with an `input_required` result and a freshly sealed state. On
	/// earlier revisions the client is asked during the call, and a canceled call ends the
	/// question.
	pub async fn ask(&self, question: Question) -> Asked {
		if !asks_forms(self.call.capabilities.as_ref()) {
			return Asked::Unsupported;
		}
		if is_modern(self.call.protocol_version.as_ref()) {
			self.ask_with_input_required(question)
		} else {
			self.ask_during_call(question).await
		}
	}

	fn ask_with_input_required(&self, question: Question) -> Asked {
		let Call {
			tool,
			arguments,
			request_state,
			input_responses,
			..
		} = &self.call;
		let flow = question.flow;
		let answer = request_state
			.as_deref()
			.filter(|state| self.states.open(state, flow, tool, arguments).is_ok())
			.and_then(|_| input_responses.get(flow.key()))
			.and_then(|response| serde_json::from_value::<ElicitResult>(response.clone()).ok());
		if let Some(answer) = answer {
			return answered(answer);
		}
		let request = InputRequest::Elicitation(ElicitRequest::new(params(question)));
		Asked::InputRequired(InputRequiredResult::new(
			Some([(flow.key().to_owned(), request)].into()),
			Some(self.states.seal(flow, tool, arguments)),
		))
	}

	async fn ask_during_call(&self, question: Question) -> Asked {
		tokio::select! {
			answer = self.call.asker.ask(params(question)) => answer.map_or(Asked::Canceled, answered),
			() = self.call.cancelled.cancelled() => Asked::Canceled,
		}
	}
}

/// A client asks forms when it declares elicitation with form mode, or without a mode, which
/// means form mode; a client that declares URL mode only does not.
fn asks_forms(capabilities: Option<&ClientCapabilities>) -> bool {
	capabilities
		.and_then(|capabilities| capabilities.elicitation.as_ref())
		.is_some_and(|elicitation| elicitation.form.is_some() || elicitation.url.is_none())
}

fn params(question: Question) -> ElicitRequestParams {
	ElicitRequestParams::FormElicitationParams {
		meta: None,
		message: question.message,
		requested_schema: question.schema,
	}
}

fn answered(answer: ElicitResult) -> Asked {
	match answer.action {
		ElicitationAction::Accept => Asked::Accepted(answer.content),
		ElicitationAction::Decline => Asked::Declined,
		// A cancellation, and any action a later revision adds.
		_ => Asked::Canceled,
	}
}
