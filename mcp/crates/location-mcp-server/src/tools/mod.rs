//! The tools. Each group module builds the routes of its tools; this module holds what they share:
//! how a tool is declared, how its arguments are read and how its outcome is answered.

pub mod errors;
pub mod geodesy;
pub mod places;

use std::sync::Arc;

use location_client::service::LocationService;
use rmcp::{
	handler::server::{router::tool::ToolRoute, wrapper::Json},
	model::{CallToolResult, JsonObject, Tool, ToolAnnotations},
};
use schemars::JsonSchema;
use serde::{Serialize, de::DeserializeOwned};

use crate::LocationMcpServer;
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
}

impl Effect {
	fn annotations(self) -> ToolAnnotations {
		let (read_only, destructive, idempotent) = match self {
			Self::Reads => (true, false, true),
			Self::Creates => (false, false, false),
			Self::Changes => (false, true, true),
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
	let tool = Tool::new(definition.name, definition.description, JsonObject::new())
		.with_title(definition.title)
		.with_input_schema::<A>()
		.with_output_schema::<O>()
		.with_annotations(definition.effect.annotations());
	let service = Arc::clone(service);
	ToolRoute::new(tool, move |arguments: JsonObject| {
		let service = Arc::clone(&service);
		async move {
			let outcome = match decode(arguments) {
				Ok(arguments) => run(service, arguments).await,
				Err(failure) => Err(failure),
			};
			outcome.map(Json).map_err(CallToolResult::from)
		}
	})
}

/// Reads a tool's arguments. A failure names the member: a missing or unknown one by its name, a
/// value of the wrong type or an unknown enum value by its path, which serde's own message omits
/// and `serde_path_to_error` adds.
fn decode<A: DeserializeOwned>(arguments: JsonObject) -> Result<A, ToolFailure> {
	serde_path_to_error::deserialize(serde_json::Value::Object(arguments))
		.map_err(|error| ToolFailure::new(error.to_string()))
}
