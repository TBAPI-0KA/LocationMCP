//! The prompts `convert-file`, `explore-place` and `compare-places`: their declarations, the
//! validation of their arguments, and the router that serves them. [`messages`] builds what they
//! answer and [`completion`] completes their arguments.
//!
//! A prompt argument is a single token, so a place is given by its id.

pub mod completion;
pub mod messages;

use std::{future::ready, sync::Arc};

use futures::future::BoxFuture;
use location_client::{coordinates::Frame, places::Place, service::LocationService};
use rmcp::{
	ErrorData,
	handler::server::{
		prompt::PromptContext,
		router::prompt::{PromptRoute, PromptRouter},
	},
	model::{GetPromptResponse, GetPromptResult, JsonObject, Prompt, PromptArgument},
};

use crate::{LocationMcpServer, resources::unknown_id_error};

/// The name of the prompt that converts a coordinate file.
pub const CONVERT_FILE: &str = "convert-file";
/// The name of the prompt that explores the surroundings of a place.
pub const EXPLORE_PLACE: &str = "explore-place";
/// The name of the prompt that compares two places.
pub const COMPARE_PLACES: &str = "compare-places";

/// The frames `convert-file` converts into, in the order completion offers them.
pub const FRAMES: [Frame; 3] = [Frame::Llh, Frame::Ecef, Frame::Enu];
/// The radius of `explore-place` when it is omitted, in meters.
pub const DEFAULT_RADIUS: f64 = 10_000.0;
/// The largest radius of `explore-place` in meters, the service's search limit.
pub const MAX_RADIUS: f64 = 21_000_000.0;

/// The prompts, each with its listing entry and its handler.
#[must_use]
pub fn router(service: &Arc<dyn LocationService>) -> PromptRouter<LocationMcpServer> {
	PromptRouter::new()
		.with_route(route(convert_file_prompt(), service, |_, arguments| {
			ready(convert_file(&arguments))
		}))
		.with_route(route(
			explore_place_prompt(),
			service,
			|service, arguments| async move { explore_place(service.as_ref(), &arguments).await },
		))
		.with_route(route(
			compare_places_prompt(),
			service,
			|service, arguments| async move { compare_places(service.as_ref(), &arguments).await },
		))
}

/// `convert-file`: the request to convert the file `path` into the frame `to`.
///
/// # Errors
/// `-32602` naming the argument for a missing `path` or `to`, or a `to` that is no frame.
pub fn convert_file(arguments: &JsonObject) -> Result<GetPromptResult, ErrorData> {
	let path = required(arguments, "path")?;
	let to = parse_frame(required(arguments, "to")?)?;
	Ok(GetPromptResult::new(messages::convert_file(path, to))
		.with_description(format!("Convert `{path}` into `{to}`.")))
}

/// `explore-place`: the place `place` and the request to find the places within `radius`.
///
/// # Errors
/// `-32602` naming the argument for a missing `place`, a `radius` that is not a number in
/// (0, [`MAX_RADIUS`]], or a place that does not exist; `-32603` when the service fails.
pub async fn explore_place(
	service: &dyn LocationService,
	arguments: &JsonObject,
) -> Result<GetPromptResult, ErrorData> {
	let id = required(arguments, "place")?;
	let radius = parse_radius(optional(arguments, "radius")?)?;
	let place = read_place(service, id, "place").await?;
	Ok(
		GetPromptResult::new(messages::explore_place(&place, radius)).with_description(format!(
			"Explore the places within {radius} meters of `{}`.",
			place.name
		)),
	)
}

/// `compare-places`: the places `from` and `to` and the request to measure the distance between them.
///
/// # Errors
/// `-32602` naming the argument for a missing argument or a place that does not exist; `-32603`
/// when the service fails.
pub async fn compare_places(
	service: &dyn LocationService,
	arguments: &JsonObject,
) -> Result<GetPromptResult, ErrorData> {
	let from_id = required(arguments, "from")?;
	let to_id = required(arguments, "to")?;
	let from = read_place(service, from_id, "from").await?;
	let to = read_place(service, to_id, "to").await?;
	Ok(GetPromptResult::new(messages::compare_places(&from, &to))
		.with_description(format!("Compare `{}` and `{}`.", from.name, to.name)))
}

/// The route of a prompt whose handler `run` takes the service and the arguments, none when the
/// client sent none.
fn route<F, Fut>(
	prompt: Prompt,
	service: &Arc<dyn LocationService>,
	run: F,
) -> PromptRoute<LocationMcpServer>
where
	F: Fn(Arc<dyn LocationService>, JsonObject) -> Fut + Copy + Send + Sync + 'static,
	Fut: Future<Output = Result<GetPromptResult, ErrorData>> + Send + 'static,
{
	let service = Arc::clone(service);
	PromptRoute::new_dyn(
		prompt,
		move |context: PromptContext<'_, LocationMcpServer>| -> BoxFuture<
			'_,
			Result<GetPromptResponse, ErrorData>,
		> {
			let service = Arc::clone(&service);
			let arguments = context.arguments.unwrap_or_default();
			Box::pin(async move { Ok(run(service, arguments).await?.into()) })
		},
	)
}

fn convert_file_prompt() -> Prompt {
	Prompt::new(
		CONVERT_FILE,
		Some("Convert a coordinate file into another frame and summarize the result."),
		Some(vec![
			PromptArgument::new("path")
				.with_title("Path")
				.with_description(
					"A CSV or GeoJSON file in an allowed directory, for example samples/capitals.csv.",
				)
				.with_required(true),
			PromptArgument::new("to")
				.with_title("Frame")
				.with_description("The frame to convert into: llh, ecef or enu.")
				.with_required(true),
		]),
	)
	.with_title("Convert a file")
}

fn explore_place_prompt() -> Prompt {
	Prompt::new(
		EXPLORE_PLACE,
		Some("Find and describe the saved places around a place."),
		Some(vec![
			PromptArgument::new("place")
				.with_title("Place")
				.with_description("The id of the place.")
				.with_required(true),
			PromptArgument::new("radius")
				.with_title("Radius")
				.with_description("The search radius in meters, 10000 when omitted.")
				.with_required(false),
		]),
	)
	.with_title("Explore a place")
}

fn compare_places_prompt() -> Prompt {
	Prompt::new(
		COMPARE_PLACES,
		Some(
			"Measure the distance between two saved places in every way and explain the differences.",
		),
		Some(vec![
			PromptArgument::new("from")
				.with_title("From")
				.with_description("The id of the first place.")
				.with_required(true),
			PromptArgument::new("to")
				.with_title("To")
				.with_description("The id of the second place.")
				.with_required(true),
		]),
	)
	.with_title("Compare two places")
}

/// The string argument `name`, absent when the client did not send it.
fn optional<'a>(arguments: &'a JsonObject, name: &str) -> Result<Option<&'a str>, ErrorData> {
	match arguments.get(name) {
		None => Ok(None),
		Some(value) => value.as_str().map(Some).ok_or_else(|| {
			ErrorData::invalid_params(format!("The argument `{name}` must be a string."), None)
		}),
	}
}

fn required<'a>(arguments: &'a JsonObject, name: &str) -> Result<&'a str, ErrorData> {
	optional(arguments, name)?.ok_or_else(|| {
		ErrorData::invalid_params(format!("The argument `{name}` is required."), None)
	})
}

fn parse_frame(value: &str) -> Result<Frame, ErrorData> {
	FRAMES
		.into_iter()
		.find(|frame| frame.to_string() == value)
		.ok_or_else(|| {
			ErrorData::invalid_params("The argument `to` must be `llh`, `ecef` or `enu`.", None)
		})
}

fn parse_radius(value: Option<&str>) -> Result<f64, ErrorData> {
	let Some(value) = value else {
		return Ok(DEFAULT_RADIUS);
	};
	value
		.parse::<f64>()
		.ok()
		.filter(|radius| *radius > 0.0 && *radius <= MAX_RADIUS)
		.ok_or_else(|| {
			ErrorData::invalid_params(
				"The argument `radius` must be a number of meters, more than 0 and at most 21,000,000.",
				None,
			)
		})
}

/// The place with the id `id`, given as the argument `argument`.
async fn read_place(
	service: &dyn LocationService,
	id: &str,
	argument: &str,
) -> Result<Place, ErrorData> {
	service.get_place(id).await.map_err(|error| {
		unknown_id_error(&error, || {
			ErrorData::invalid_params(
				format!("The argument `{argument}` names no place: there is none with id `{id}`."),
				None,
			)
		})
	})
}
