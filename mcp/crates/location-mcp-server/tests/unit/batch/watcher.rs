use std::{
	future::pending,
	sync::{
		Arc, Mutex,
		atomic::{AtomicUsize, Ordering},
	},
	time::Duration,
};

use location_client::{
	conversions::{BatchConversionRequest, SourcePoints},
	coordinates::{Frame, LlhPoint},
	error::ServiceError,
	events::{EventPayload, ServiceEvent},
	feed::{EventFeed, FeedSignal, FeedSubscription, MockEventFeed},
	jobs::{Job, JobStatus},
	problems::{JOB_FINISHED, ProblemDetails},
	service::{LocationService, MockLocationService},
};
use location_mcp_server::batch::watcher::{FeedJobWatcher, JobWatcher, Outcome, Progress};
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;

use super::{JOB_ID, job};

const POLL: Duration = Duration::from_secs(1);
const TOTAL: u64 = 100;

fn request() -> BatchConversionRequest {
	BatchConversionRequest {
		points: SourcePoints::Llh(vec![LlhPoint {
			latitude: 48.8584,
			longitude: 2.2945,
			height: 0.0,
		}]),
		to: Frame::Ecef,
		origin: None,
	}
}

fn running(processed: u64) -> Job {
	job(JobStatus::Running, processed, TOTAL)
}

fn completed() -> Job {
	job(JobStatus::Completed, TOTAL, TOTAL)
}

fn event(payload: EventPayload) -> FeedSignal {
	FeedSignal::Event(ServiceEvent { id: 1, payload })
}

/// A service that accepts the request and answers the reads of the job with `reads`, in order,
/// counting them.
fn service(reads: Vec<Result<Job, ServiceError>>) -> (MockLocationService, Arc<AtomicUsize>) {
	let mut service = MockLocationService::new();
	service
		.expect_submit_batch()
		.times(1)
		.returning(|_| Ok(job(JobStatus::Queued, 0, TOTAL)));
	let count = Arc::new(AtomicUsize::new(0));
	let counted = Arc::clone(&count);
	let mut reads = reads.into_iter();
	service
		.expect_get_job()
		.withf(|id| id == JOB_ID)
		.returning(move |_| {
			counted.fetch_add(1, Ordering::SeqCst);
			reads.next().expect("no further read of the job")
		});
	(service, count)
}

/// A feed whose subscription receives `signals`, and then what the test sends.
fn feed(signals: Vec<FeedSignal>) -> (Arc<dyn EventFeed>, broadcast::Sender<FeedSignal>) {
	let (sender, receiver) = broadcast::channel(64);
	for signal in signals {
		sender.send(signal).expect("an open channel");
	}
	let mut feed = MockEventFeed::new();
	feed.expect_subscribe()
		.times(1)
		.return_once(move || FeedSubscription::new(receiver));
	(Arc::new(feed), sender)
}

/// A progress callback that records the `processed` values it receives.
fn recorder() -> (Progress, Arc<Mutex<Vec<u64>>>) {
	let seen = Arc::new(Mutex::new(Vec::new()));
	let recorded = Arc::clone(&seen);
	let progress: Progress = Arc::new(move |job: Job| {
		recorded.lock().unwrap().push(job.processed);
		Box::pin(async {})
	});
	(progress, seen)
}

fn watcher(service: MockLocationService, feed: Arc<dyn EventFeed>) -> FeedJobWatcher {
	let service: Arc<dyn LocationService> = Arc::new(service);
	FeedJobWatcher::new(service, feed, POLL)
}

#[tokio::test(start_paused = true)]
async fn progress_follows_the_jobs_events_in_order_until_it_completes() {
	let (service, reads) = service(vec![Ok(running(0)), Ok(running(0))]);
	let (feed, _sender) = feed(vec![
		FeedSignal::Connected,
		event(EventPayload::JobProgress(running(10))),
		event(EventPayload::JobProgress(running(5))),
		event(EventPayload::JobProgress(Job {
			id: "0197f3a2-6c1e-7b52-9d4a-000000000000".to_owned(),
			..running(50)
		})),
		event(EventPayload::JobProgress(running(10))),
		event(EventPayload::JobProgress(running(40))),
		event(EventPayload::JobCompleted(completed())),
	]);
	let (progress, seen) = recorder();
	let outcome = watcher(service, feed)
		.run(&request(), progress, CancellationToken::new())
		.await;
	assert_eq!(outcome, Ok(Outcome::Completed(completed())));
	assert_eq!(*seen.lock().unwrap(), [10, 40]);
	// The read after subscribing, and the one at `Connected`.
	assert_eq!(reads.load(Ordering::SeqCst), 2);
}

#[tokio::test(start_paused = true)]
async fn a_job_already_ended_at_the_first_read_ends_the_watch() {
	let mut failed = job(JobStatus::Failed, 3, TOTAL);
	failed.error = Some("interrupted".to_owned());
	let (service, _) = service(vec![Ok(failed.clone())]);
	let (feed, _sender) = feed(Vec::new());
	let (progress, _) = recorder();
	let outcome = watcher(service, feed)
		.run(&request(), progress, CancellationToken::new())
		.await;
	assert_eq!(outcome, Ok(Outcome::Failed(failed)));
}

#[tokio::test(start_paused = true)]
async fn until_a_first_signal_the_job_is_read_every_poll_interval() {
	let (service, reads) = service(vec![
		Ok(running(0)),
		Ok(running(30)),
		Ok(running(30)),
		Ok(completed()),
	]);
	let (feed, _sender) = feed(Vec::new());
	let (progress, seen) = recorder();
	let started = tokio::time::Instant::now();
	let outcome = watcher(service, feed)
		.run(&request(), progress, CancellationToken::new())
		.await;
	assert_eq!(outcome, Ok(Outcome::Completed(completed())));
	assert_eq!(*seen.lock().unwrap(), [30]);
	assert_eq!(reads.load(Ordering::SeqCst), 4);
	assert_eq!(started.elapsed(), POLL * 3);
}

#[tokio::test(start_paused = true)]
async fn a_connected_feed_is_not_polled_and_a_disconnected_one_is() {
	let (service, reads) = service(vec![
		Ok(running(0)),
		Ok(running(0)),
		Ok(running(60)),
		Ok(completed()),
	]);
	let (feed, sender) = feed(vec![FeedSignal::Connected]);
	let (progress, seen) = recorder();
	let watcher = watcher(service, feed);
	let task = tokio::spawn(async move {
		watcher
			.run(&request(), progress, CancellationToken::new())
			.await
	});
	tokio::time::sleep(POLL * 10).await;
	assert_eq!(
		reads.load(Ordering::SeqCst),
		2,
		"no polling while connected"
	);

	sender
		.send(FeedSignal::Disconnected)
		.expect("the watcher listens");
	let outcome = task.await.expect("the watch");
	assert_eq!(outcome, Ok(Outcome::Completed(completed())));
	assert_eq!(*seen.lock().unwrap(), [60]);
	assert_eq!(reads.load(Ordering::SeqCst), 4);
}

#[tokio::test(start_paused = true)]
async fn a_reset_reads_the_job_at_once_and_then_polls() {
	let (service, reads) = service(vec![
		Ok(running(0)),
		Ok(running(0)),
		Ok(running(70)),
		Ok(completed()),
	]);
	let (feed, _sender) = feed(vec![FeedSignal::Connected, FeedSignal::Reset]);
	let (progress, seen) = recorder();
	let started = tokio::time::Instant::now();
	let outcome = watcher(service, feed)
		.run(&request(), progress, CancellationToken::new())
		.await;
	assert_eq!(outcome, Ok(Outcome::Completed(completed())));
	assert_eq!(*seen.lock().unwrap(), [70]);
	assert_eq!(reads.load(Ordering::SeqCst), 4);
	assert_eq!(started.elapsed(), POLL);
}

#[tokio::test(start_paused = true)]
async fn an_unreachable_service_is_waited_out() {
	let (service, _) = service(vec![
		Err(ServiceError::Unavailable),
		Err(ServiceError::Timeout),
		Ok(completed()),
	]);
	let (feed, _sender) = feed(vec![FeedSignal::Disconnected]);
	let (progress, _) = recorder();
	let outcome = watcher(service, feed)
		.run(&request(), progress, CancellationToken::new())
		.await;
	assert_eq!(outcome, Ok(Outcome::Completed(completed())));
}

#[tokio::test(start_paused = true)]
async fn another_failure_of_the_service_ends_the_watch_and_cancels_the_job() {
	// At the first read, and at a later one.
	for reads in [
		vec![Err(ServiceError::UnexpectedResponse)],
		vec![Ok(running(0)), Err(ServiceError::UnexpectedResponse)],
	] {
		let (mut service, _) = service(reads);
		service
			.expect_cancel_job()
			.withf(|id| id == JOB_ID)
			.times(1)
			.returning(|_| Ok(job(JobStatus::Cancelled, 0, TOTAL)));
		let (feed, _sender) = feed(vec![FeedSignal::Reset]);
		let (progress, _) = recorder();
		let outcome = watcher(service, feed)
			.run(&request(), progress, CancellationToken::new())
			.await;
		assert_eq!(outcome, Err(ServiceError::UnexpectedResponse));
	}
}

#[tokio::test(start_paused = true)]
async fn a_job_that_cannot_be_cancelled_leaves_the_failure_as_it_is() {
	let (mut service, _) = service(vec![Err(ServiceError::UnexpectedResponse)]);
	service
		.expect_cancel_job()
		.times(1)
		.returning(|_| Err(ServiceError::Unavailable));
	let (feed, _sender) = feed(Vec::new());
	let (progress, _) = recorder();
	let outcome = watcher(service, feed)
		.run(&request(), progress, CancellationToken::new())
		.await;
	assert_eq!(outcome, Err(ServiceError::UnexpectedResponse));
}

#[tokio::test(start_paused = true)]
async fn a_rejected_request_creates_no_job_to_follow() {
	let mut service = MockLocationService::new();
	service
		.expect_submit_batch()
		.returning(|_| Err(ServiceError::Unavailable));
	// The feed is never subscribed to.
	let feed: Arc<dyn EventFeed> = Arc::new(MockEventFeed::new());
	let (progress, _) = recorder();
	let outcome = watcher(service, feed)
		.run(&request(), progress, CancellationToken::new())
		.await;
	assert_eq!(outcome, Err(ServiceError::Unavailable));
}

#[tokio::test(start_paused = true)]
async fn cancelling_the_call_cancels_the_job() {
	for answer in [
		Ok(job(JobStatus::Cancelled, 10, TOTAL)),
		Err(ServiceError::Problem(ProblemDetails {
			problem_type: JOB_FINISHED.to_owned(),
			title: "Job finished".to_owned(),
			status: 409,
			detail: None,
			errors: Vec::new(),
			job_status: Some(JobStatus::Completed),
		})),
	] {
		let (mut service, _) = service(vec![Ok(running(0)), Ok(running(0))]);
		service
			.expect_cancel_job()
			.withf(|id| id == JOB_ID)
			.times(1)
			.return_once(move |_| answer);
		let (feed, _sender) = feed(vec![FeedSignal::Connected]);
		let (progress, _) = recorder();
		let cancel = CancellationToken::new();
		let watcher = watcher(service, feed);
		let token = cancel.clone();
		let task = tokio::spawn(async move { watcher.run(&request(), progress, token).await });
		tokio::time::sleep(POLL).await;
		cancel.cancel();
		assert_eq!(task.await.expect("the watch"), Ok(Outcome::Abandoned));
	}
}

#[tokio::test(start_paused = true)]
async fn a_stopped_feed_leaves_polling() {
	let (service, _) = service(vec![Ok(running(0)), Ok(completed())]);
	let (feed, sender) = feed(Vec::new());
	drop(sender);
	let (progress, _) = recorder();
	let outcome = watcher(service, feed)
		.run(&request(), progress, CancellationToken::new())
		.await;
	assert_eq!(outcome, Ok(Outcome::Completed(completed())));
}

#[tokio::test(start_paused = true)]
async fn a_progress_report_that_never_ends_does_not_hold_up_the_cancellation() {
	let (mut service, _) = service(vec![Ok(running(0)), Ok(running(0))]);
	service
		.expect_cancel_job()
		.withf(|id| id == JOB_ID)
		.times(1)
		.returning(|_| Ok(job(JobStatus::Cancelled, 10, TOTAL)));
	let (feed, _sender) = feed(vec![
		FeedSignal::Connected,
		event(EventPayload::JobProgress(running(10))),
	]);
	// A client that stopped reading: no report is ever taken.
	let reports = Arc::new(AtomicUsize::new(0));
	let counted = Arc::clone(&reports);
	let progress: Progress = Arc::new(move |_| {
		counted.fetch_add(1, Ordering::SeqCst);
		Box::pin(pending())
	});
	let cancel = CancellationToken::new();
	let watcher = watcher(service, feed);
	let token = cancel.clone();
	let task = tokio::spawn(async move { watcher.run(&request(), progress, token).await });
	tokio::time::sleep(POLL).await;
	assert_eq!(reports.load(Ordering::SeqCst), 1, "a report is pending");
	cancel.cancel();
	let outcome = tokio::time::timeout(POLL, task)
		.await
		.expect("the watch sees the cancellation")
		.expect("the watch");
	assert_eq!(outcome, Ok(Outcome::Abandoned));
}
