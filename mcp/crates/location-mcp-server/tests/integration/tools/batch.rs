//! The batch tools through clients of both eras: tasks for 2026-07-28 clients that declare the
//! extension, the call with progress notifications for every other client, and files.

use std::{
	future::{Future, ready},
	path::Path,
	sync::{Arc, Mutex},
	time::Duration,
};

use location_client::{
	conversions::{BatchConversionRequest, ConvertedPoint, SourcePoints},
	coordinates::{EcefPoint, EnuPoint, Frame},
	error::ServiceError,
	events::{EventPayload, ServiceEvent},
	feed::{EventFeed, FeedSignal, FeedSubscription, MockEventFeed},
	jobs::{Job, JobResult, JobStatus},
	problems::{
		ErrorLocation, JOB_FINISHED, ProblemDetails, VALIDATION_ERROR, ValidationErrorItem,
	},
	service::{LocationService, MockLocationService},
};
use location_mcp_server::{
	LocationMcpServer,
	batch::{Batches, task::QUEUED, watcher::FeedJobWatcher},
	files::{FileAccess, FilePoints, MockFileAccess, PointLocation, fs::FsFileAccess},
	subscriptions::{SubscriptionHub, hub::InMemorySubscriptionHub},
};
use rmcp::{
	ClientHandler, RoleClient, ServiceError as ClientError,
	model::{
		CallToolRequestParams, CallToolResponse, CallToolResult, CancelTaskParams,
		ClientCapabilities, ClientConfig, ErrorCode, GetTaskParams, ProgressNotificationParam,
		TaskPayload, TaskStatus, UpdateTaskParams,
	},
	service::{MaybeSendFuture, NotificationContext, RunningService},
};
use serde_json::{Value, json};
use tokio::sync::broadcast;

use crate::support::{Era, connect_client, eventually, request_states, serve, within};

const JOB_ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91";
/// The interval of the tasks, as `[tasks] poll_interval_ms` sets it.
const TASK_POLL: Duration = Duration::from_millis(1000);
/// How often the watcher reads a job while the feed cannot be trusted; short, so tests stay fast.
const WATCH_POLL: Duration = Duration::from_millis(20);

/// The service's side of one job: its state, which the test advances, and the requests it got.
#[derive(Clone)]
struct FakeJob {
	job: Arc<Mutex<Job>>,
	requests: Arc<Mutex<Vec<BatchConversionRequest>>>,
	cancels: Arc<Mutex<usize>>,
	reads: Arc<Mutex<usize>>,
}

impl FakeJob {
	fn new() -> Self {
		Self {
			job: Arc::new(Mutex::new(Job {
				id: JOB_ID.to_owned(),
				status: JobStatus::Queued,
				from: Frame::Llh,
				to: Frame::Ecef,
				origin: None,
				total: 3,
				processed: 0,
				created_at: "2026-03-14T09:26:53.589Z".to_owned(),
				updated_at: "2026-03-14T09:26:53.589Z".to_owned(),
				started_at: None,
				finished_at: None,
				error: None,
			})),
			requests: Arc::new(Mutex::new(Vec::new())),
			cancels: Arc::new(Mutex::new(0)),
			reads: Arc::new(Mutex::new(0)),
		}
	}

	fn job(&self) -> Job {
		self.job.lock().unwrap().clone()
	}

	/// The job as an event would carry it at `processed` points, while the service's state stays.
	fn running(&self, processed: u64) -> Job {
		Job {
			status: JobStatus::Running,
			processed,
			..self.job()
		}
	}

	/// Waits until the job has been read once, as a watcher does after subscribing.
	async fn read_once(&self) {
		eventually("the job is read", || *self.reads.lock().unwrap() > 0).await;
	}

	/// Moves the job to `status` with `processed` points, and returns it.
	fn advance(&self, status: JobStatus, processed: u64) -> Job {
		let mut job = self.job.lock().unwrap();
		job.status = status;
		job.processed = processed;
		job.clone()
	}

	fn requests(&self) -> Vec<BatchConversionRequest> {
		self.requests.lock().unwrap().clone()
	}

	fn cancels(&self) -> usize {
		*self.cancels.lock().unwrap()
	}

	/// A service that runs this job: the batch creates it, reads answer its state, its result has
	/// as many points as the job, and a cancellation cancels it unless it has finished.
	fn service(&self) -> Arc<dyn LocationService> {
		let mut service = MockLocationService::new();
		let (job, requests) = (Arc::clone(&self.job), Arc::clone(&self.requests));
		service.expect_submit_batch().returning(move |request| {
			let mut job = job.lock().unwrap();
			job.total = request.points.len() as u64;
			job.from = request.points.frame();
			job.to = request.to;
			requests.lock().unwrap().push(request.clone());
			Ok(job.clone())
		});
		let (job, reads) = (Arc::clone(&self.job), Arc::clone(&self.reads));
		service.expect_get_job().returning(move |id| {
			if id != JOB_ID {
				return Err(not_found());
			}
			*reads.lock().unwrap() += 1;
			Ok(job.lock().unwrap().clone())
		});
		let job = Arc::clone(&self.job);
		service.expect_job_result().returning(move |_| {
			let total = job.lock().unwrap().total;
			Ok(JobResult {
				points: vec![ecef(); usize::try_from(total).unwrap()],
			})
		});
		let (job, cancels) = (Arc::clone(&self.job), Arc::clone(&self.cancels));
		service.expect_cancel_job().returning(move |id| {
			if id != JOB_ID {
				return Err(not_found());
			}
			*cancels.lock().unwrap() += 1;
			let mut job = job.lock().unwrap();
			match job.status {
				JobStatus::Completed | JobStatus::Failed => Err(finished(job.status)),
				_ => {
					job.status = JobStatus::Cancelled;
					Ok(job.clone())
				}
			}
		});
		Arc::new(service)
	}
}

fn ecef() -> ConvertedPoint {
	ConvertedPoint::Ecef(EcefPoint {
		x: 6_378_137.0,
		y: 0.0,
		z: 0.0,
	})
}

fn not_found() -> ServiceError {
	ServiceError::Problem(ProblemDetails {
		problem_type: "about:blank".to_owned(),
		title: "Not Found".to_owned(),
		status: 404,
		detail: None,
		errors: Vec::new(),
		job_status: None,
	})
}

fn finished(status: JobStatus) -> ServiceError {
	ServiceError::Problem(ProblemDetails {
		problem_type: JOB_FINISHED.to_owned(),
		title: "Job finished".to_owned(),
		status: 409,
		detail: None,
		errors: Vec::new(),
		job_status: Some(status),
	})
}

/// The service's event stream as the test drives it.
struct Stream {
	sender: broadcast::Sender<FeedSignal>,
}

impl Stream {
	fn new() -> (Self, Arc<dyn EventFeed>) {
		let (sender, _) = broadcast::channel(64);
		let subscriptions = sender.clone();
		let mut feed = MockEventFeed::new();
		feed.expect_subscribe()
			.returning(move || FeedSubscription::new(subscriptions.subscribe()));
		(Self { sender }, Arc::new(feed))
	}

	/// Waits until a watcher follows the stream.
	async fn followed(&self) {
		eventually("a watcher follows the event stream", || {
			self.sender.receiver_count() > 0
		})
		.await;
	}

	fn send(&self, signal: FeedSignal) {
		self.sender
			.send(signal)
			.expect("a watcher follows the stream");
	}

	fn event(&self, payload: EventPayload) {
		self.send(FeedSignal::Event(ServiceEvent { id: 1, payload }));
	}
}

/// A client that records the progress notifications it receives.
#[derive(Clone)]
struct Recorder {
	config: ClientConfig,
	progress: Arc<Mutex<Vec<ProgressNotificationParam>>>,
}

impl ClientHandler for Recorder {
	fn get_info(&self) -> ClientConfig {
		self.config.clone()
	}

	fn on_progress(
		&self,
		params: ProgressNotificationParam,
		_context: NotificationContext<RoleClient>,
	) -> impl Future<Output = ()> + MaybeSendFuture + '_ {
		self.progress.lock().unwrap().push(params);
		ready(())
	}
}

type Client = RunningService<RoleClient, Recorder>;

/// A handler on `service`, with `files` and a watcher over `feed`, and a client of `era` that
/// declares the Tasks extension when `tasks` is set.
async fn connect(
	service: Arc<dyn LocationService>,
	feed: Arc<dyn EventFeed>,
	files: Arc<dyn FileAccess>,
	era: Era,
	tasks: bool,
) -> (Client, Arc<Mutex<Vec<ProgressNotificationParam>>>) {
	let hub: Arc<dyn SubscriptionHub> = Arc::new(InMemorySubscriptionHub::default());
	let batches = Batches {
		files,
		watcher: Arc::new(FeedJobWatcher::new(Arc::clone(&service), feed, WATCH_POLL)),
		poll_interval: TASK_POLL,
	};
	let io = serve(
		LocationMcpServer::new("dev", &service, &hub, &batches, &request_states()),
		64 * 1024,
	);
	let mut config = era.client_config();
	if tasks {
		config.capabilities = ClientCapabilities::builder().enable_tasks().build();
	}
	let progress = Arc::new(Mutex::new(Vec::new()));
	let recorder = Recorder {
		config,
		progress: Arc::clone(&progress),
	};
	(connect_client(io, era, recorder).await, progress)
}

/// A handler whose batch tools run `job` and whose files must not be read.
async fn connect_job(
	job: &FakeJob,
	era: Era,
	tasks: bool,
) -> (Client, Stream, Arc<Mutex<Vec<ProgressNotificationParam>>>) {
	let (stream, feed) = Stream::new();
	let (client, progress) = connect(
		job.service(),
		feed,
		Arc::new(MockFileAccess::new()),
		era,
		tasks,
	)
	.await;
	(client, stream, progress)
}

fn three_points() -> Value {
	let point = json!({ "latitude": 48.8584, "longitude": 2.2945 });
	json!({ "from": "llh", "to": "ecef", "points": [point, point, point] })
}

fn request(name: &'static str, arguments: Value) -> CallToolRequestParams {
	let Value::Object(arguments) = arguments else {
		panic!("tool arguments are an object");
	};
	CallToolRequestParams::new(name).with_arguments(arguments)
}

async fn call_once(client: &Client, name: &'static str, arguments: Value) -> CallToolResponse {
	within(name, client.call_tool_once(request(name, arguments)))
		.await
		.unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The result of a call answered without a task.
async fn call(client: &Client, name: &'static str, arguments: Value) -> CallToolResult {
	match call_once(client, name, arguments).await {
		CallToolResponse::Complete(result) => result,
		other => panic!("{name}: expected a result, got {other:?}"),
	}
}

fn first_text(result: &CallToolResult) -> &str {
	&result.content[0].as_text().expect("a text first").text
}

fn link_uris(result: &Value) -> Vec<&str> {
	result["content"]
		.as_array()
		.expect("content")
		.iter()
		.filter_map(|block| block["uri"].as_str())
		.collect()
}

#[tokio::test]
async fn a_modern_client_with_the_extension_follows_a_task_to_its_result() {
	let job = FakeJob::new();
	let (client, _stream, _) = connect_job(&job, Era::Modern, true).await;
	let CallToolResponse::Task(created) =
		call_once(&client, "convert_points", three_points()).await
	else {
		panic!("a task");
	};
	let task = &created.task;
	assert_eq!(task.task_id, JOB_ID);
	assert_eq!(task.status, TaskStatus::Working);
	assert_eq!(task.status_message.as_deref(), Some(QUEUED));
	assert_eq!(task.ttl_ms, None);
	assert_eq!(task.poll_interval_ms, Some(1000));
	assert_eq!(task.created_at, job.job().created_at);
	assert_eq!(job.requests().len(), 1);

	job.advance(JobStatus::Running, 1);
	let working = within("get", client.get_task(GetTaskParams::new(JOB_ID)))
		.await
		.expect("the task");
	assert_eq!(working.task.status(), TaskStatus::Working);
	assert_eq!(
		working.task.task.status_message.as_deref(),
		Some("Converted 1 of 3 points")
	);

	job.advance(JobStatus::Completed, 3);
	let completed = within("get", client.get_task(GetTaskParams::new(JOB_ID)))
		.await
		.expect("the task");
	let TaskPayload::Completed { result } = &completed.task.payload else {
		panic!("a completed task: {completed:?}");
	};
	let result = Value::Object(result.clone());
	assert_eq!(result["isError"], false);
	assert_eq!(result["structuredContent"]["job"]["id"], JOB_ID);
	assert_eq!(
		result["structuredContent"]["points"]
			.as_array()
			.map(Vec::len),
		Some(3)
	);
	assert_eq!(
		link_uris(&result),
		[
			format!("location://jobs/{JOB_ID}/result"),
			format!("location://jobs/{JOB_ID}"),
		]
	);
}

#[tokio::test]
async fn a_failed_job_completes_its_task_with_an_error_result() {
	let job = FakeJob::new();
	let (client, _stream, _) = connect_job(&job, Era::Modern, true).await;
	call_once(&client, "convert_points", three_points()).await;
	job.job.lock().unwrap().error = Some("interrupted".to_owned());
	job.advance(JobStatus::Failed, 1);
	let failed = within("get", client.get_task(GetTaskParams::new(JOB_ID)))
		.await
		.expect("the task");
	assert_eq!(failed.task.status(), TaskStatus::Completed);
	let TaskPayload::Completed { result } = &failed.task.payload else {
		panic!("a completed task: {failed:?}");
	};
	assert_eq!(result["isError"], true);
	assert!(
		result["content"][0]["text"]
			.as_str()
			.is_some_and(|text| text.contains("interrupted")),
		"{result:?}"
	);
}

#[tokio::test]
async fn cancelling_a_task_cancels_its_job_and_leaves_a_finished_one_as_it_is() {
	let job = FakeJob::new();
	let (client, _stream, _) = connect_job(&job, Era::Modern, true).await;
	call_once(&client, "convert_points", three_points()).await;
	job.advance(JobStatus::Running, 1);
	within("cancel", client.cancel_task(CancelTaskParams::new(JOB_ID)))
		.await
		.expect("cancelled");
	let cancelled = within("get", client.get_task(GetTaskParams::new(JOB_ID)))
		.await
		.expect("the task");
	assert_eq!(cancelled.task.status(), TaskStatus::Cancelled);
	assert_eq!(job.job().status, JobStatus::Cancelled);

	job.advance(JobStatus::Completed, 3);
	within("cancel", client.cancel_task(CancelTaskParams::new(JOB_ID)))
		.await
		.expect("a finished task is left as it is");
	let completed = within("get", client.get_task(GetTaskParams::new(JOB_ID)))
		.await
		.expect("the task");
	assert_eq!(completed.task.status(), TaskStatus::Completed);
	assert_eq!(job.cancels(), 2);
}

#[tokio::test]
async fn an_update_is_accepted_and_changes_nothing() {
	let job = FakeJob::new();
	let (client, _stream, _) = connect_job(&job, Era::Modern, true).await;
	call_once(&client, "convert_points", three_points()).await;
	job.advance(JobStatus::Running, 2);
	let responses = [("origin".to_owned(), json!({ "action": "decline" }))].into();
	within(
		"update",
		client.update_task(UpdateTaskParams::new(JOB_ID, responses)),
	)
	.await
	.expect("accepted");
	assert_eq!(job.job().processed, 2);
	assert_eq!(job.job().status, JobStatus::Running);
}

#[tokio::test]
async fn an_id_that_is_no_jobs_is_invalid_params() {
	let job = FakeJob::new();
	let (client, _stream, _) = connect_job(&job, Era::Modern, true).await;
	let unknown = "0197f3a2-6c1e-7b52-9d4a-000000000000";
	let errors = [
		within("get", client.get_task(GetTaskParams::new(unknown)))
			.await
			.map(|_| ()),
		within("cancel", client.cancel_task(CancelTaskParams::new(unknown))).await,
	];
	for error in errors {
		let Err(ClientError::McpError(error)) = error else {
			panic!("a protocol error: {error:?}");
		};
		assert_eq!(error.code, ErrorCode::INVALID_PARAMS);
	}
}

#[tokio::test]
async fn every_other_client_gets_the_result_when_the_job_ends_with_progress_first() {
	for (era, tasks) in [
		(Era::Legacy, false),
		(Era::Legacy, true),
		(Era::Modern, false),
	] {
		let job = FakeJob::new();
		let (client, stream, progress) = connect_job(&job, era, tasks).await;
		let call = tokio::spawn(async move {
			let result = call(&client, "convert_points", three_points()).await;
			(client, result)
		});
		stream.followed().await;
		job.read_once().await;
		stream.event(EventPayload::JobProgress(job.running(1)));
		stream.event(EventPayload::JobProgress(job.running(2)));
		stream.event(EventPayload::JobCompleted(
			job.advance(JobStatus::Completed, 3),
		));
		let (_client, result) = within("the call", call).await.expect("the call");
		// The client may handle the notifications after it hands over the result.
		eventually("two progress notifications", || {
			progress.lock().unwrap().len() == 2
		})
		.await;

		assert_eq!(result.is_error, Some(false), "{era:?}");
		let structured = result
			.structured_content
			.clone()
			.expect("structured content");
		assert_eq!(structured["points"].as_array().map(Vec::len), Some(3));
		assert!(
			first_text(&result).contains("Converted 3 points"),
			"{result:?}"
		);
		let progress = progress.lock().unwrap().clone();
		let values: Vec<(f64, Option<f64>, Option<String>)> = progress
			.into_iter()
			.map(|notification| {
				(
					notification.progress,
					notification.total,
					notification.message,
				)
			})
			.collect();
		assert_eq!(
			values,
			[
				(1.0, Some(3.0), Some("Converted 1 of 3 points".to_owned())),
				(2.0, Some(3.0), Some("Converted 2 of 3 points".to_owned())),
			],
			"{era:?} with tasks {tasks}"
		);
	}
}

#[tokio::test]
async fn a_call_outlives_a_dropped_event_stream() {
	for era in [Era::Legacy, Era::Modern] {
		let job = FakeJob::new();
		let (client, stream, _) = connect_job(&job, era, false).await;
		let call = tokio::spawn(async move {
			let result = call(&client, "convert_points", three_points()).await;
			(client, result)
		});
		stream.followed().await;
		stream.send(FeedSignal::Disconnected);
		// No event tells the end of the job: the watcher reads it.
		job.advance(JobStatus::Completed, 3);
		let (_client, result) = within("the call", call).await.expect("the call");
		assert_eq!(result.is_error, Some(false), "{era:?}");
	}
}

#[tokio::test]
async fn cancelling_a_call_cancels_its_job() {
	for era in [Era::Legacy, Era::Modern] {
		let job = FakeJob::new();
		let (client, stream, _) = connect_job(&job, era, false).await;
		let client = Arc::new(client);
		let caller = Arc::clone(&client);
		let call = tokio::spawn(async move {
			caller
				.call_tool_once(request("convert_points", three_points()))
				.await
		});
		stream.followed().await;
		stream.event(EventPayload::JobProgress(
			job.advance(JobStatus::Running, 1),
		));
		// Dropping the request makes the client send `notifications/cancelled`.
		call.abort();
		eventually("the job is cancelled", || job.cancels() == 1).await;
		assert_eq!(job.job().status, JobStatus::Cancelled, "{era:?}");
		assert_eq!(job.job().processed, 1);
	}
}

#[tokio::test]
async fn a_job_cancelled_elsewhere_ends_the_call_with_an_error() {
	let job = FakeJob::new();
	let (client, stream, _) = connect_job(&job, Era::Legacy, false).await;
	let call = tokio::spawn(async move {
		let result = call(&client, "convert_points", three_points()).await;
		(client, result)
	});
	stream.followed().await;
	stream.event(EventPayload::JobCancelled(
		job.advance(JobStatus::Cancelled, 1),
	));
	let (_client, result) = within("the call", call).await.expect("the call");
	assert_eq!(result.is_error, Some(true));
	assert!(first_text(&result).contains("cancelled"), "{result:?}");
}

#[tokio::test]
async fn an_enu_batch_without_origin_names_origin_and_creates_no_job() {
	for era in [Era::Legacy, Era::Modern] {
		// The mocks have no expectations: a job or a read would fail the test.
		let (_stream, feed) = Stream::new();
		let (client, _) = connect(
			Arc::new(MockLocationService::new()),
			feed,
			Arc::new(MockFileAccess::new()),
			era,
			true,
		)
		.await;
		let point = json!({ "latitude": 1, "longitude": 2 });
		for (name, arguments) in [
			(
				"convert_points",
				json!({ "from": "llh", "to": "enu", "points": [point] }),
			),
			(
				"convert_file",
				json!({ "path": "offsets.csv", "from": "enu", "to": "llh" }),
			),
		] {
			let result = call(&client, name, arguments).await;
			assert_eq!(result.is_error, Some(true), "{era:?} {name}");
			assert!(first_text(&result).starts_with("origin:"), "{result:?}");
		}
		let result = call(
			&client,
			"convert_points",
			json!({ "from": "llh", "to": "ecef", "points": [] }),
		)
		.await;
		assert!(first_text(&result).starts_with("points:"), "{result:?}");
	}
}

#[tokio::test]
async fn an_enu_file_without_origin_is_refused_once_parsed_and_creates_no_job() {
	for era in [Era::Legacy, Era::Modern] {
		// Only the file tells that its frame is ENU, so it is read; the service mock has no
		// expectations, so a job would fail the test.
		let mut files = MockFileAccess::new();
		files.expect_read_points().times(1).returning(|_, _| {
			Ok(FilePoints {
				points: SourcePoints::Enu(vec![EnuPoint {
					east: 1.0,
					north: 2.0,
					up: 3.0,
				}]),
				locations: vec![PointLocation::Line(2)],
			})
		});
		let (_stream, feed) = Stream::new();
		let (client, _) = connect(
			Arc::new(MockLocationService::new()),
			feed,
			Arc::new(files),
			era,
			true,
		)
		.await;
		let result = call(
			&client,
			"convert_file",
			json!({ "path": "offsets.csv", "to": "llh" }),
		)
		.await;
		assert_eq!(result.is_error, Some(true), "{era:?}");
		assert!(first_text(&result).starts_with("origin:"), "{result:?}");
	}
}

fn samples() -> Arc<dyn FileAccess> {
	let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../samples");
	let root = dunce::canonicalize(root).expect("the repository's samples");
	Arc::new(FsFileAccess::new(vec![root], 4_194_304, 10_000).expect("file access"))
}

/// The path of a sample relative to the tests' working directory, the crate's directory.
const CAPITALS: &str = "../../../samples/capitals.csv";
/// Ten `Point` features, then one `MultiPoint` of two positions.
const LANDMARKS: &str = "../../../samples/landmarks.geojson";

/// A service that rejects the latitude of the point at `index` of every batch, as its validation
/// does a latitude above 90.
fn rejecting_latitude(index: usize) -> Arc<dyn LocationService> {
	let mut service = MockLocationService::new();
	service.expect_submit_batch().returning(move |_| {
		Err(ServiceError::Problem(ProblemDetails {
			problem_type: VALIDATION_ERROR.to_owned(),
			title: "Bad Request".to_owned(),
			status: 400,
			detail: None,
			errors: vec![ValidationErrorItem {
				detail: "Too big: expected number to be <=90".to_owned(),
				location: ErrorLocation::Pointer(format!("#/points/{index}/latitude")),
			}],
			job_status: None,
		}))
	});
	Arc::new(service)
}

#[tokio::test]
async fn a_point_the_service_rejects_is_named_by_its_place_in_the_file() {
	// A task for the modern client, the call itself for the legacy one.
	for era in [Era::Legacy, Era::Modern] {
		for (path, index, place) in [
			(CAPITALS, 5, "line 7"),
			(LANDMARKS, 3, "feature 3"),
			(LANDMARKS, 11, "feature 10, point 1"),
		] {
			let (_stream, feed) = Stream::new();
			let (client, _) = connect(rejecting_latitude(index), feed, samples(), era, true).await;
			let result = call(
				&client,
				"convert_file",
				json!({ "path": path, "to": "ecef" }),
			)
			.await;
			assert_eq!(result.is_error, Some(true), "{era:?}: {result:?}");
			assert_eq!(
				first_text(&result),
				format!("path: {place}: `latitude`: Too big: expected number to be <=90"),
				"{era:?}"
			);
		}
	}
}

#[tokio::test]
async fn a_sample_file_converts_in_both_eras() {
	for era in [Era::Legacy, Era::Modern] {
		let job = FakeJob::new();
		let (stream, feed) = Stream::new();
		let (client, _) = connect(job.service(), feed, samples(), era, false).await;
		let call = tokio::spawn(async move {
			let result = call(
				&client,
				"convert_file",
				json!({ "path": CAPITALS, "from": "llh", "to": "ecef" }),
			)
			.await;
			(client, result)
		});
		stream.followed().await;
		stream.event(EventPayload::JobCompleted(
			job.advance(JobStatus::Completed, 40),
		));
		let (_client, result) = within("the call", call).await.expect("the call");
		assert_eq!(result.is_error, Some(false), "{era:?}: {result:?}");
		let requests = job.requests();
		assert_eq!(requests.len(), 1);
		assert_eq!(requests[0].points.frame(), Frame::Llh);
		assert_eq!(requests[0].points.len(), 40);
		assert_eq!(requests[0].to, Frame::Ecef);
	}
}

#[tokio::test]
async fn a_file_whose_frame_differs_from_from_creates_no_job() {
	let (_stream, feed) = Stream::new();
	let (client, _) = connect(
		Arc::new(MockLocationService::new()),
		feed,
		samples(),
		Era::Modern,
		true,
	)
	.await;
	let result = call(
		&client,
		"convert_file",
		json!({ "path": CAPITALS, "from": "ecef", "to": "llh" }),
	)
	.await;
	assert_eq!(result.is_error, Some(true));
	assert_eq!(
		first_text(&result),
		"from: the file declares `llh`, not `ecef`."
	);
}

#[tokio::test]
async fn a_file_outside_the_samples_names_the_allowed_directories() {
	let (_stream, feed) = Stream::new();
	let (client, _) = connect(
		Arc::new(MockLocationService::new()),
		feed,
		samples(),
		Era::Legacy,
		false,
	)
	.await;
	let result = call(
		&client,
		"convert_file",
		json!({ "path": "Cargo.toml", "to": "ecef" }),
	)
	.await;
	assert_eq!(result.is_error, Some(true));
	let text = first_text(&result);
	assert!(
		text.starts_with("path: outside the allowed directories"),
		"{text}"
	);
	assert!(text.contains("samples"), "{text}");
}

#[tokio::test]
async fn a_task_outlives_the_server_that_created_it() {
	let job = FakeJob::new();
	let (first, _first_stream, _) = connect_job(&job, Era::Modern, true).await;
	let CallToolResponse::Task(created) = call_once(&first, "convert_points", three_points()).await
	else {
		panic!("a task");
	};
	first
		.cancel()
		.await
		.expect("the first server's client closes");

	// Another handler on the same service, as after a restart: the task lived only in the job.
	let (second, _second_stream, _) = connect_job(&job, Era::Modern, true).await;
	job.advance(JobStatus::Running, 2);
	let task = within(
		"get",
		second.get_task(GetTaskParams::new(created.task.task_id.clone())),
	)
	.await
	.expect("the task");
	assert_eq!(task.task.status(), TaskStatus::Working);
	assert_eq!(
		task.task.task.status_message.as_deref(),
		Some("Converted 2 of 3 points")
	);
}
