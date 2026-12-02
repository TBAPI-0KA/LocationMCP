//! Batch conversions: many points, given in the call or read from a coordinate file, converted as
//! one job of the service, which the client follows as a task or as the call itself.

use std::{future::ready, path::PathBuf, sync::Arc};

use futures::future::BoxFuture;
use location_client::{
	conversions::BatchConversionRequest,
	coordinates::{Frame, LlhPoint},
	jobs::Job,
	service::LocationService,
};
use rmcp::{
	RoleServer,
	handler::server::{
		router::tool::{ToolRoute, ToolRouter},
		tool::{InputResponses, RequestState},
	},
	model::{CallToolResponse, CallToolResult, JsonObject, ProgressNotificationParam},
	service::RequestContext,
};
use schemars::JsonSchema;
use serde::{Deserialize, de::DeserializeOwned};

use super::{
	Definition, Effect, Halt, declare, decode,
	errors::{Subject, ToolFailure},
	geodesy::{Llh, PointMembers, source_points},
};
use crate::{
	LocationMcpServer,
	batch::{
		Batches, converted, inline_points,
		result::{self, BatchOutput},
		task,
		watcher::{Outcome, Progress},
	},
	elicitation::{
		origin::resolve_origin,
		questioner::{Call, Questioner},
		state::RequestStates,
	},
	files::{FileAccess, FilePoints, PointLocation},
	is_modern,
	legacy::{SessionState, logging::service_for, roots::client_roots},
};

/// The answer to a call that was cancelled while its job ran.
const CALL_CANCELLED: &str = "The call was cancelled, and its job with it.";
/// The answer to a call that was cancelled before it created a job.
const CANCELLED_BEFORE_JOB: &str = "The call was cancelled before it created a job.";

/// The routes of `convert_points` and `convert_file`, which ask for a missing ENU origin with
/// states sealed by `states`.
#[must_use]
pub fn router(
	service: &Arc<dyn LocationService>,
	batches: &Batches,
	states: &RequestStates,
) -> ToolRouter<LocationMcpServer> {
	let files = Arc::clone(&batches.files);
	ToolRouter::new()
		.with_route(batch_route(
			&CONVERT_POINTS,
			service,
			batches,
			states,
			|questioner, _, arguments| async move {
				points_request(&questioner, arguments)
					.await
					.map(PreparedBatch::from)
			},
		))
		.with_route(batch_route(
			&CONVERT_FILE,
			service,
			batches,
			states,
			move |questioner, context, arguments| {
				let files = Arc::clone(&files);
				async move {
					let Some(client_roots) = client_roots(&context).await else {
						return Err(ToolFailure::new(CANCELLED_BEFORE_JOB).into());
					};
					file_request(files.as_ref(), &questioner, &client_roots, arguments).await
				}
			},
		))
}

const CONVERT_POINTS: Definition = Definition {
	name: "convert_points",
	title: "Convert points",
	description: "Converts many points between coordinate frames on the WGS 84 datum, as one batch \
		job of the location service. `points` holds at least one point, each in the members of the \
		frame `from`: `latitude`, `longitude` and optionally `height` for `llh` (degrees, and meters \
		above the ellipsoid), `x`, `y` and `z` for `ecef`, `east`, `north` and `up` for `enu` \
		(meters). `origin`, an LLH point, is required when `from` or `to` is `enu`. Returns the job \
		and, for at most 100 points, the converted points in input order, with links to the job \
		and to its result; a client that supports tasks gets a task to poll instead.",
	effect: Effect::Creates,
	opens_map: false,
};

const CONVERT_FILE: Definition = Definition {
	name: "convert_file",
	title: "Convert file",
	description: "Converts the points of a coordinate file between frames on the WGS 84 datum, as \
		one batch job of the location service. `path` names a `.csv`, `.geojson` or `.json` file in \
		one of the server's allowed directories, relative to the server's working directory or \
		absolute. A CSV file has a header row whose columns give the frame: `latitude`, `longitude` \
		and optionally `height` for `llh`; `x`, `y` and `z` for `ecef`; `east`, `north` and `up` \
		for `enu`; other columns are ignored. A GeoJSON file holds `Point` and `MultiPoint` \
		geometries, each position longitude, latitude and an optional height, in `llh`. `from`, \
		when given, must match the file's frame. `origin`, an LLH point, is required when the \
		file's frame or `to` is `enu`. Returns the job and, for at most 100 points, the converted \
		points in input order, with links to the job and to its result; a client that supports \
		tasks gets a task to poll instead.",
	effect: Effect::Creates,
	opens_map: false,
};

/// The arguments of `convert_points`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConvertPointsArguments {
	/// The frame of `points`.
	from: Frame,
	/// The frame to convert the points into.
	to: Frame,
	/// At least one point, each in the members of `from`: `latitude`, `longitude` and optionally `height` for `llh`; `x`, `y` and `z` for `ecef`; `east`, `north` and `up` for `enu`.
	#[schemars(length(min = 1))]
	points: Vec<PointMembers>,
	/// The origin of the local tangent plane, an LLH point; required when `from` or `to` is `enu`.
	origin: Option<Llh>,
}

/// The arguments of `convert_file`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConvertFileArguments {
	/// A `.csv`, `.geojson` or `.json` file in an allowed directory, relative to the server's working directory or absolute.
	path: String,
	/// The frame to convert the points into.
	to: Frame,
	/// The frame of the file's points, which the file declares; when given, it must match.
	from: Option<Frame>,
	/// The origin of the local tangent plane, an LLH point; required when the file's frame or `to` is `enu`.
	origin: Option<Llh>,
}

/// A batch ready to submit: the job request and, for the points of a file, where each sits in it,
/// so that a point the service rejects is named by its place in the file.
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedBatch {
	pub request: BatchConversionRequest,
	/// Where each point sits in the file, in the order of the request's points; `None` for points
	/// given in the call.
	pub locations: Option<Vec<PointLocation>>,
}

impl From<BatchConversionRequest> for PreparedBatch {
	fn from(request: BatchConversionRequest) -> Self {
		Self {
			request,
			locations: None,
		}
	}
}

/// The job request of `convert_points`, once every point has the members of `from` and an ENU
/// frame has its origin, asked of the user through `questioner` when the call gives none.
///
/// # Errors
/// When `points` is empty, when a point lacks the members of `from` or has others, while the
/// client is asked for the origin, or when no origin is given although a frame is ENU.
pub async fn points_request(
	questioner: &Questioner,
	arguments: ConvertPointsArguments,
) -> Result<BatchConversionRequest, Halt> {
	let ConvertPointsArguments {
		from,
		to,
		points,
		origin,
	} = arguments;
	if points.is_empty() {
		return Err(ToolFailure::new("points: at least one point.").into());
	}
	let points = source_points(from, points)?;
	let origin = resolve_origin(questioner, Some(from), to, origin.map(LlhPoint::from)).await?;
	Ok(BatchConversionRequest { points, to, origin })
}

/// The job request of `convert_file`, with where each point sits in the file. The file is read
/// from the allowed directories and from `client_roots`, those a legacy client declared. A missing
/// origin is asked of the user through `questioner` before the file is read when the call names
/// `enu`, and right after parsing when only the frame the file declares is ENU.
///
/// # Errors
/// While the client is asked for the origin, when no origin is given although a frame is ENU,
/// when the file cannot be read as points, or when `from` is not the file's frame.
pub async fn file_request(
	files: &dyn FileAccess,
	questioner: &Questioner,
	client_roots: &[PathBuf],
	arguments: ConvertFileArguments,
) -> Result<PreparedBatch, Halt> {
	let ConvertFileArguments {
		path,
		to,
		from,
		origin,
	} = arguments;
	let origin = resolve_origin(questioner, from, to, origin.map(LlhPoint::from)).await?;
	let FilePoints { points, locations } = files
		.read_points(&path, client_roots)
		.await
		.map_err(|error| ToolFailure::new(format!("path: {error}")))?;
	let declared = points.frame();
	if let Some(from) = from
		&& from != declared
	{
		return Err(ToolFailure::new(format!(
			"from: the file declares `{declared}`, not `{from}`."
		))
		.into());
	}
	let origin = resolve_origin(questioner, Some(declared), to, origin).await?;
	Ok(PreparedBatch {
		request: BatchConversionRequest { points, to, origin },
		locations: Some(locations),
	})
}

/// The route of a batch tool whose `prepare` turns its arguments into the job request, asking the
/// user through the call's questioner where it must; it gets the call's context too. A failure to
/// read the arguments or to prepare the request answers with an `isError` result and a question
/// with an `input_required` one; in either case no job, and so no task, is created.
fn batch_route<A, F, Fut>(
	definition: &Definition,
	service: &Arc<dyn LocationService>,
	batches: &Batches,
	states: &RequestStates,
	prepare: F,
) -> ToolRoute<LocationMcpServer>
where
	A: DeserializeOwned + JsonSchema + Send + 'static,
	F: Fn(Questioner, RequestContext<RoleServer>, A) -> Fut + Clone + Send + Sync + 'static,
	Fut: Future<Output = Result<PreparedBatch, Halt>> + Send + 'static,
{
	let tool = declare::<A, BatchOutput>(definition);
	let (service, batches, states, name) = (
		Arc::clone(service),
		batches.clone(),
		states.clone(),
		definition.name,
	);
	ToolRoute::new(
		tool,
		move |arguments: JsonObject,
		      context: RequestContext<RoleServer>,
		      RequestState(state): RequestState,
		      InputResponses(responses): InputResponses| {
			let (service, batches, prepare) = (
				service_for(&service, &context),
				batches.clone(),
				prepare.clone(),
			);
			let call = Call::new(name, arguments.clone(), &context, state, responses);
			let questioner = Questioner::new(&states, call);
			async move {
				let request = match decode(arguments) {
					Ok(arguments) => prepare(questioner, context.clone(), arguments).await,
					Err(failure) => Err(failure.into()),
				};
				match request {
					Ok(batch) => run(service.as_ref(), &batches, &batch, &context).await,
					Err(halt) => halt.into(),
				}
			}
		},
	)
}

/// A task for a 2026-07-28 request whose client declares the Tasks extension; for any other
/// request, the result once the job ends, with progress notifications while it runs. A legacy
/// session is told in its log when the job is submitted and when it ends.
async fn run(
	service: &dyn LocationService,
	batches: &Batches,
	batch: &PreparedBatch,
	context: &RequestContext<RoleServer>,
) -> CallToolResponse {
	let request = &batch.request;
	let subject = Subject {
		file: batch.locations.as_deref(),
		..Subject::default()
	};
	if answers_with_task(context) {
		return match service.submit_batch(request).await {
			Ok(job) => task::created(&job, batches.poll_interval).into(),
			Err(error) => CallToolResult::from(ToolFailure::service(&error, subject)).into(),
		};
	}
	let job = batches
		.watcher
		.run(request, progress(context), context.ct.clone());
	let outcome = match SessionState::of(context) {
		Some(session) => session.log.job(request.points.len(), job).await,
		None => job.await,
	};
	let result = match outcome {
		Ok(Outcome::Completed(job)) => match inline_points(service, &job).await {
			Ok(points) => result::completed(&job, points),
			Err(error) => ToolFailure::service(&error, subject).into(),
		},
		Ok(Outcome::Failed(job)) => result::failed(&job),
		Ok(Outcome::Cancelled(job)) => result::cancelled(&job),
		Ok(Outcome::Abandoned) => ToolFailure::new(CALL_CANCELLED).into(),
		Err(error) => ToolFailure::service(&error, subject).into(),
	};
	result.into()
}

/// rmcp implements the Tasks extension of 2026-07-28 only, so a client of an earlier revision
/// never gets a task, whatever it declares.
fn answers_with_task(context: &RequestContext<RoleServer>) -> bool {
	is_modern(context.protocol_version().as_ref())
		&& context
			.client_capabilities()
			.is_some_and(|capabilities| capabilities.supports_tasks())
}

/// Progress notifications on the request's own stream, when the request carries a progress
/// token; nothing otherwise.
fn progress(context: &RequestContext<RoleServer>) -> Progress {
	let Some(token) = context.meta.get_progress_token() else {
		return Arc::new(|_| Box::pin(ready(())));
	};
	let peer = context.peer.clone();
	Arc::new(move |job: Job| -> BoxFuture<'static, ()> {
		#[expect(
			clippy::cast_precision_loss,
			reason = "point counts stay far below the 2^52 an f64 holds exactly"
		)]
		let notification = ProgressNotificationParam::new(token.clone(), job.processed as f64)
			.with_total(job.total as f64)
			.with_message(converted(&job));
		let peer = peer.clone();
		Box::pin(async move {
			// A client that is gone takes no progress; the job's outcome still ends the call.
			let _ = peer.notify_progress(notification).await;
		})
	})
}
