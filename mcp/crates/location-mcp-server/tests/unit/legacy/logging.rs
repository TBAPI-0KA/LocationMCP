//! The session log through a recording sink: the level filter, the messages and their content.

use std::{sync::Arc, time::Duration};

use location_client::{
	coordinates::Frame,
	error::ServiceError,
	jobs::{Job, JobStatus},
	places::{Place, PlaceCreate, PlacePatch},
	problems::ProblemDetails,
	service::{LocationService, MockLocationService},
};
use location_mcp_server::{
	batch::watcher::Outcome,
	legacy::logging::{
		FEED_CONNECTED, FEED_DISCONNECTED, PLACE_CREATED, PLACE_DELETED, PLACE_UPDATED,
		ReportingService, SERVICE_UNAVAILABLE, SessionLog,
	},
};
use rmcp::model::{JsonObject, LoggingLevel, SetLevelRequestParams};
use serde_json::{Value, json};

use super::{received, recording};

const ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";

fn place() -> Place {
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

fn job(status: JobStatus) -> Job {
	Job {
		id: "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91".to_owned(),
		status,
		from: Frame::Llh,
		to: Frame::Ecef,
		origin: None,
		total: 3,
		processed: 3,
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:54.000Z".to_owned(),
		started_at: None,
		finished_at: None,
		error: None,
	}
}

/// The arguments of a `create_place` call.
fn arguments() -> JsonObject {
	let value = json!({ "name": "Eiffel Tower", "latitude": 48.8584, "longitude": 2.2945 });
	let Value::Object(arguments) = value else {
		panic!("an object: {value}");
	};
	arguments
}

fn level(level: LoggingLevel) -> SetLevelRequestParams {
	SetLevelRequestParams::new(level)
}

/// One message at each level the server uses: a tool call at `debug`, a job at `info` (two
/// messages), and an outage at `warning`.
async fn one_of_each(log: &SessionLog) {
	log.tool_called("list_places", None).await;
	log.job(3, async {
		Ok(Outcome::Completed(job(JobStatus::Completed)))
	})
	.await
	.expect("an outcome");
	log.service_unavailable().await;
}

#[tokio::test]
async fn a_new_session_receives_info_and_above_but_no_debug() {
	let (sink, recorded) = recording();
	one_of_each(&SessionLog::new(sink)).await;
	let levels: Vec<LoggingLevel> = received(&recorded)
		.into_iter()
		.map(|(level, _)| level)
		.collect();
	assert_eq!(
		levels,
		[
			LoggingLevel::Info,
			LoggingLevel::Info,
			LoggingLevel::Warning
		]
	);
}

#[tokio::test]
async fn the_level_a_client_sets_is_the_lowest_it_receives() {
	for (set, count) in [
		(LoggingLevel::Debug, 4),
		(LoggingLevel::Info, 3),
		(LoggingLevel::Notice, 1),
		(LoggingLevel::Warning, 1),
		(LoggingLevel::Error, 0),
		(LoggingLevel::Emergency, 0),
	] {
		let (sink, recorded) = recording();
		let log = SessionLog::new(sink);
		log.set_level(&level(set));
		one_of_each(&log).await;
		assert_eq!(received(&recorded).len(), count, "{set:?}");
	}
}

#[tokio::test]
async fn clones_share_the_level() {
	let (sink, recorded) = recording();
	let log = SessionLog::new(sink);
	log.clone().set_level(&level(LoggingLevel::Debug));
	log.tool_called("list_places", None).await;
	assert_eq!(received(&recorded).len(), 1);
}

#[tokio::test]
async fn a_tool_call_carries_the_size_of_its_arguments_and_not_their_content() {
	let (sink, recorded) = recording();
	let log = SessionLog::new(sink);
	log.set_level(&level(LoggingLevel::Debug));
	let arguments = arguments();
	log.tool_called("create_place", Some(&arguments)).await;
	log.tool_called("list_places", None).await;
	let size = serde_json::to_vec(&arguments).unwrap().len();
	assert_eq!(
		received(&recorded),
		[
			(
				LoggingLevel::Debug,
				format!("Tool call `create_place` with {size} bytes of arguments.")
			),
			(
				LoggingLevel::Debug,
				"Tool call `list_places` with 0 bytes of arguments.".to_owned()
			),
		]
	);
}

#[tokio::test(start_paused = true)]
async fn a_job_is_told_when_it_is_submitted_and_how_it_ends_after_how_long() {
	for (outcome, ended) in [
		(Outcome::Completed(job(JobStatus::Completed)), "completed"),
		(Outcome::Failed(job(JobStatus::Failed)), "failed"),
		(
			Outcome::Cancelled(job(JobStatus::Cancelled)),
			"was cancelled",
		),
		(Outcome::Abandoned, "was cancelled with its call"),
	] {
		let (sink, recorded) = recording();
		let log = SessionLog::new(sink);
		let followed = log
			.job(40, async {
				tokio::time::sleep(Duration::from_millis(812)).await;
				Ok(outcome.clone())
			})
			.await;
		assert_eq!(followed, Ok(outcome));
		assert_eq!(
			received(&recorded),
			[
				(
					LoggingLevel::Info,
					"Submitting a batch job of 40 points.".to_owned()
				),
				(
					LoggingLevel::Info,
					format!("The batch job of 40 points {ended} after 812 ms.")
				),
			]
		);
	}
}

#[tokio::test]
async fn a_job_the_service_cannot_take_is_an_outage_or_nothing_more() {
	for (error, warned) in [
		(ServiceError::Unavailable, true),
		(ServiceError::Timeout, true),
		(ServiceError::UnexpectedResponse, false),
	] {
		let (sink, recorded) = recording();
		let log = SessionLog::new(sink);
		let followed = log.job(40, async { Err(error.clone()) }).await;
		assert_eq!(followed, Err(error.clone()));
		let mut expected = vec![(
			LoggingLevel::Info,
			"Submitting a batch job of 40 points.".to_owned(),
		)];
		if warned {
			expected.push((LoggingLevel::Warning, SERVICE_UNAVAILABLE.to_owned()));
		}
		assert_eq!(received(&recorded), expected, "{error:?}");
	}
}

#[tokio::test]
async fn the_feed_is_told_as_a_warning() {
	let (sink, recorded) = recording();
	let log = SessionLog::new(sink);
	log.feed_changed(false).await.expect("delivered");
	log.feed_changed(true).await.expect("delivered");
	assert_eq!(
		received(&recorded),
		[
			(LoggingLevel::Warning, FEED_DISCONNECTED.to_owned()),
			(LoggingLevel::Warning, FEED_CONNECTED.to_owned()),
		]
	);
}

#[tokio::test]
async fn a_session_above_warning_is_not_told_of_the_feed() {
	let (sink, recorded) = recording();
	let log = SessionLog::new(sink);
	log.set_level(&level(LoggingLevel::Error));
	log.feed_changed(false).await.expect("nothing to deliver");
	assert_eq!(received(&recorded), []);
}

/// A service that creates, updates and deletes the Eiffel Tower.
fn changing() -> MockLocationService {
	let mut service = MockLocationService::new();
	service.expect_create_place().returning(|_| Ok(place()));
	service.expect_update_place().returning(|_, _| Ok(place()));
	service.expect_delete_place().returning(|_| Ok(()));
	service.expect_get_place().returning(|_| Ok(place()));
	service
		.expect_list_places()
		.returning(|_, _| Err(not_found()));
	service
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

fn create() -> PlaceCreate {
	PlaceCreate {
		name: "Eiffel Tower".to_owned(),
		description: None,
		latitude: 48.8584,
		longitude: 2.2945,
		height: 0.0,
		tags: Vec::new(),
	}
}

#[tokio::test]
async fn each_place_change_is_told_without_the_place() {
	let (sink, recorded) = recording();
	let service = ReportingService::new(Arc::new(changing()), SessionLog::new(sink));
	assert_eq!(service.create_place(&create()).await, Ok(place()));
	assert_eq!(
		service.update_place(ID, &PlacePatch::default()).await,
		Ok(place())
	);
	assert_eq!(service.delete_place(ID).await, Ok(()));
	assert_eq!(service.get_place(ID).await, Ok(place()));
	assert_eq!(service.list_places(50, None).await, Err(not_found()));
	let messages = received(&recorded);
	assert_eq!(
		messages,
		[
			(LoggingLevel::Info, PLACE_CREATED.to_owned()),
			(LoggingLevel::Info, PLACE_UPDATED.to_owned()),
			(LoggingLevel::Info, PLACE_DELETED.to_owned()),
		]
	);
	for (_, text) in &messages {
		for content in [ID, "Eiffel", "48.8584", "landmark"] {
			assert!(!text.contains(content), "{text}");
		}
	}
}

#[tokio::test]
async fn a_service_out_of_reach_is_told_on_any_call() {
	let mut service = MockLocationService::new();
	service
		.expect_get_place()
		.returning(|_| Err(ServiceError::Unavailable));
	service
		.expect_create_place()
		.returning(|_| Err(ServiceError::Timeout));
	let (sink, recorded) = recording();
	let service = ReportingService::new(Arc::new(service), SessionLog::new(sink));
	assert_eq!(service.get_place(ID).await, Err(ServiceError::Unavailable));
	assert_eq!(
		service.create_place(&create()).await,
		Err(ServiceError::Timeout)
	);
	assert_eq!(
		received(&recorded),
		[
			(LoggingLevel::Warning, SERVICE_UNAVAILABLE.to_owned()),
			(LoggingLevel::Warning, SERVICE_UNAVAILABLE.to_owned()),
		]
	);
}

#[tokio::test]
async fn a_service_that_answers_passes_its_answers_on_untold() {
	let mut service = MockLocationService::new();
	service.expect_get_place().returning(|_| Err(not_found()));
	let service: Arc<dyn LocationService> = Arc::new(service);
	let (sink, recorded) = recording();
	let reporting = ReportingService::new(service, SessionLog::new(sink));
	assert_eq!(reporting.get_place(ID).await, Err(not_found()));
	assert_eq!(received(&recorded), []);
}
