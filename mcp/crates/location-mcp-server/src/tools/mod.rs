//! The tools. Each group module builds the routes of its tools; this module holds what they share:
//! how a tool is declared, how its arguments are read and how its outcome is answered.

pub mod batch;
pub mod errors;
pub mod geodesy;
pub mod places;

use std::sync::Arc;

use location_client::{places::Place, service::LocationService};
use rmcp::{
	ErrorData, RoleServer,
	handler::server::{
		router::tool::ToolRoute,
		tool::{InputResponses, RequestState},
	},
	model::{
		CallToolResponse, CallToolResult, ContentBlock, InputRequiredResult, JsonObject, Resource,
		Tool, ToolAnnotations,
	},
	service::RequestContext,
};
use schemars::JsonSchema;
use serde::{Serialize, de::DeserializeOwned};
use tokio_util::sync::CancellationToken;

use crate::{
	LocationMcpServer,
	elicitation::{
		questioner::{Call, Questioner},
		state::RequestStates,
	},
	legacy::{logging::service_for, sampling::Sampler},
	resources::place_link,
	view,
};
use errors::ToolFailure;

/// What a tool does to the service's data, which fixes its annotations. No tool reaches beyond the
/// service, so every tool is closed-world.
#[derive(Debug, Clone, Copy)]
enum Effect {
	/// Read-only and idempotent.
	Reads,
	/// Neither destructive nor idempotent: each call adds data.
	Creates,
	/// Destructive and idempotent: changes or removes data, the same way on every repetition.
	Changes,
	/// Destructive and not idempotent: replaces data with a value that may differ on each call.
	Rewrites,
}

impl Effect {
	fn annotations(self) -> ToolAnnotations {
		let (read_only, destructive, idempotent) = match self {
			Self::Reads => (true, false, true),
			Self::Creates => (false, false, false),
			Self::Changes => (false, true, true),
			Self::Rewrites => (false, true, false),
		};
		ToolAnnotations::new()
			.read_only(read_only)
			.destructive(destructive)
			.idempotent(idempotent)
			.open_world(false)
	}
}

/// How a tool presents itself in the listing; its schemas come from its handler's types.
#[derive(Debug)]
struct Definition {
	name: &'static str,
	title: &'static str,
	description: &'static str,
	effect: Effect,
	/// Whether a host that renders the map view shows the tool's result in it.
	opens_map: bool,
}

/// An output that holds saved places: its result links each of them as a resource.
pub trait LinkedPlaces {
	/// The places to link, in the order of the output.
	fn linked_places(&self) -> Vec<&Place>;
}

/// How a call that may ask the user ends before its output: with a failure, or with the question
/// the client answers by retrying the call.
#[derive(Debug)]
pub enum Halt {
	/// The text of the call's `isError` result.
	Failure(ToolFailure),
	/// The `input_required` result that asks the question.
	Question(InputRequiredResult),
}

impl From<ToolFailure> for Halt {
	fn from(failure: ToolFailure) -> Self {
		Self::Failure(failure)
	}
}

impl From<Halt> for CallToolResponse {
	fn from(halt: Halt) -> Self {
		match halt {
			Halt::Failure(failure) => CallToolResult::from(failure).into(),
			Halt::Question(result) => result.into(),
		}
	}
}

/// The route of a tool whose handler `run` takes the arguments as an `A` and answers an `O`.
///
/// The input and output schemas are those of `A` and `O`, so the schema a client sees and the type
/// the handler reads cannot drift apart. Arguments that do not deserialize and failures of `run`
/// answer with an `isError` result; a success answers with `O` as structured content and as text.
fn route<A, O, F, Fut>(
	definition: &Definition,
	service: &Arc<dyn LocationService>,
	run: F,
) -> ToolRoute<LocationMcpServer>
where
	A: DeserializeOwned + JsonSchema + Send + 'static,
	O: Serialize + JsonSchema + Send + 'static,
	F: Fn(Arc<dyn LocationService>, A) -> Fut + Copy + Send + Sync + 'static,
	Fut: Future<Output = Result<O, ToolFailure>> + Send + 'static,
{
	let run = move |service, _: RequestContext<RoleServer>, arguments| run(service, arguments);
	build_route(definition, service, run, |_| Vec::new())
}

/// [`route`] for a tool whose output holds saved places: its result also carries a
/// `resource_link` per place, after the text.
fn linked_route<A, O, F, Fut>(
	definition: &Definition,
	service: &Arc<dyn LocationService>,
	run: F,
) -> ToolRoute<LocationMcpServer>
where
	A: DeserializeOwned + JsonSchema + Send + 'static,
	O: LinkedPlaces + Serialize + JsonSchema + Send + 'static,
	F: Fn(Arc<dyn LocationService>, A) -> Fut + Copy + Send + Sync + 'static,
	Fut: Future<Output = Result<O, ToolFailure>> + Send + 'static,
{
	let run = move |service, _: RequestContext<RoleServer>, arguments| run(service, arguments);
	build_route(definition, service, run, links::<O>)
}

/// [`linked_route`] for a tool whose handler `run` asks the client's model: it takes the call's
/// sampler and cancellation too.
fn sampling_route<A, F, Fut>(
	definition: &Definition,
	service: &Arc<dyn LocationService>,
	run: F,
) -> ToolRoute<LocationMcpServer>
where
	A: DeserializeOwned + JsonSchema + Send + 'static,
	F: Fn(Arc<dyn LocationService>, Arc<dyn Sampler>, CancellationToken, A) -> Fut
		+ Copy
		+ Send
		+ Sync
		+ 'static,
	Fut: Future<Output = Result<Place, ToolFailure>> + Send + 'static,
{
	let run = move |service, context: RequestContext<RoleServer>, arguments| {
		run(service, Arc::new(context.peer), context.ct, arguments)
	};
	build_route(definition, service, run, links::<Place>)
}

/// The route of every tool that cannot ask the user: `run` takes the service, the call's context
/// and the arguments. For a legacy call the service tells the call's session of outages and place
/// changes.
fn build_route<A, O, F, Fut>(
	definition: &Definition,
	service: &Arc<dyn LocationService>,
	run: F,
	links: fn(&O) -> Vec<Resource>,
) -> ToolRoute<LocationMcpServer>
where
	A: DeserializeOwned + JsonSchema + Send + 'static,
	O: Serialize + JsonSchema + Send + 'static,
	F: Fn(Arc<dyn LocationService>, RequestContext<RoleServer>, A) -> Fut
		+ Copy
		+ Send
		+ Sync
		+ 'static,
	Fut: Future<Output = Result<O, ToolFailure>> + Send + 'static,
{
	let tool = declare::<A, O>(definition);
	let service = Arc::clone(service);
	ToolRoute::new(
		tool,
		move |arguments: JsonObject, context: RequestContext<RoleServer>| {
			let service = service_for(&service, &context);
			async move {
				let outcome = match decode(arguments) {
					Ok(arguments) => run(service, context, arguments).await,
					Err(failure) => Err(failure),
				};
				match outcome {
					Ok(output) => success(&output, links(&output)),
					Err(failure) => Ok(CallToolResult::from(failure)),
				}
			}
		},
	)
}

/// A `resource_link` for each place `output` holds.
fn links<O: LinkedPlaces>(output: &O) -> Vec<Resource> {
	output.linked_places().into_iter().map(place_link).collect()
}

/// The route of a tool whose handler `run` may ask the user: it takes the call's questioner too,
/// and ends with an `O`, a failure, or a question. Its result links nothing.
fn asking_route<A, O, F, Fut>(
	definition: &Definition,
	service: &Arc<dyn LocationService>,
	states: &RequestStates,
	run: F,
) -> ToolRoute<LocationMcpServer>
where
	A: DeserializeOwned + JsonSchema + Send + 'static,
	O: Serialize + JsonSchema + Send + 'static,
	F: Fn(Arc<dyn LocationService>, Questioner, A) -> Fut + Copy + Send + Sync + 'static,
	Fut: Future<Output = Result<O, Halt>> + Send + 'static,
{
	let tool = declare::<A, O>(definition);
	let (service, states, name) = (Arc::clone(service), states.clone(), definition.name);
	ToolRoute::new(
		tool,
		move |arguments: JsonObject,
		      context: RequestContext<RoleServer>,
		      RequestState(state): RequestState,
		      InputResponses(responses): InputResponses| {
			let service = service_for(&service, &context);
			let call = Call::new(name, arguments.clone(), &context, state, responses);
			let questioner = Questioner::new(&states, call);
			async move {
				let outcome = match decode(arguments) {
					Ok(arguments) => run(service, questioner, arguments).await,
					Err(failure) => Err(failure.into()),
				};
				match outcome {
					Ok(output) => success(&output, Vec::new()).map(CallToolResponse::from),
					Err(halt) => Ok(halt.into()),
				}
			}
		},
	)
}

/// The listing entry of a tool: its definition, with the input schema of `A` and the output schema
/// of `O`.
fn declare<A: JsonSchema + 'static, O: JsonSchema + 'static>(definition: &Definition) -> Tool {
	let tool = Tool::new(definition.name, definition.description, JsonObject::new())
		.with_title(definition.title)
		.with_input_schema::<A>()
		.with_output_schema::<O>()
		.with_annotations(definition.effect.annotations());
	if definition.opens_map {
		tool.with_meta(view::tool_meta())
	} else {
		tool
	}
}

/// `output` as structured content and as its text copy, followed by `links`.
fn success<O: Serialize>(output: &O, links: Vec<Resource>) -> Result<CallToolResult, ErrorData> {
	let value = serde_json::to_value(output).map_err(|_| {
		ErrorData::internal_error("The tool's output could not be serialized.", None)
	})?;
	let mut result = CallToolResult::structured(value);
	result
		.content
		.extend(links.into_iter().map(ContentBlock::resource_link));
	Ok(result)
}

/// Reads a tool's arguments. A failure names the member: a missing or unknown one by its name, a
/// value of the wrong type or an unknown enum value by its path, which serde's own message omits
/// and `serde_path_to_error` adds.
fn decode<A: DeserializeOwned>(arguments: JsonObject) -> Result<A, ToolFailure> {
	serde_path_to_error::deserialize(serde_json::Value::Object(arguments))
		.map_err(|error| ToolFailure::new(error.to_string()))
}
