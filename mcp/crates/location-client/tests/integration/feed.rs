//! The follower over `HttpEventConnector`, against the service instance on 127.0.0.1:43263.
//! Other tests change places and jobs at the same time, so each test picks out its own events.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use location_client::{
	conversions::{BatchConversionRequest, SourcePoints},
	coordinates::{Frame, LlhPoint},
	error::ServiceError,
	events::{EventPayload, ServiceEvent},
	feed::{ByteStream, EventConnector, EventFeed, EventFollower, FeedSignal, FeedSubscription},
	http::HttpEventConnector,
	places::PlacePatch,
	service::LocationService,
};
use tokio_util::sync::CancellationToken;

use crate::support::{service, service_url, unique_place, within};

/// Opens its first connection after `first`, as a follower that had received that event would.
struct ResumingConnector {
	inner: HttpEventConnector,
	first: Mutex<Option<u64>>,
}

#[async_trait]
impl EventConnector for ResumingConnector {
	async fn connect(&self, last_event_id: Option<u64>) -> Result<ByteStream, ServiceError> {
		let resume_after = self.first.lock().expect("lock").take().or(last_event_id);
		self.inner.connect(resume_after).await
	}
}

fn http_connector() -> HttpEventConnector {
	HttpEventConnector::new(&service_url()).expect("connector")
}

/// A follower's subscription once it is connected, past the `Reset` of its first connection; the
/// follower stops when the token drops.
async fn connected(connector: Arc<dyn EventConnector>) -> (FeedSubscription, CancellationToken) {
	let shutdown = CancellationToken::new();
	let mut subscription = EventFollower::spawn(connector, shutdown.clone()).subscribe();
	let first = within("connected", subscription.recv()).await;
	assert_eq!(first, Some(FeedSignal::Connected));
	let second = within("the first connection's reset", subscription.recv()).await;
	assert_eq!(second, Some(FeedSignal::Reset));
	(subscription, shutdown)
}

/// The next event that `wanted` picks; other events and signals are skipped.
async fn next_event(
	subscription: &mut FeedSubscription,
	wanted: impl Fn(&ServiceEvent) -> bool,
) -> ServiceEvent {
	within("an event", async {
		loop {
			match subscription.recv().await {
				Some(FeedSignal::Event(event)) if wanted(&event) => return event,
				Some(_) => {}
				None => panic!("the feed stopped"),
			}
		}
	})
	.await
}

fn place_id(event: &ServiceEvent) -> Option<&str> {
	match &event.payload {
		EventPayload::PlaceCreated(place)
		| EventPayload::PlaceUpdated(place)
		| EventPayload::PlaceDeleted(place) => Some(&place.id),
		_ => None,
	}
}

fn job_id(event: &ServiceEvent) -> Option<&str> {
	match &event.payload {
		EventPayload::JobProgress(job)
		| EventPayload::JobCompleted(job)
		| EventPayload::JobFailed(job)
		| EventPayload::JobCancelled(job) => Some(&job.id),
		_ => None,
	}
}

#[tokio::test]
async fn place_changes_arrive_with_the_place() {
	let (mut subscription, _shutdown) = connected(Arc::new(http_connector())).await;
	let service = service();
	let created = within("create", service.create_place(&unique_place("Followed")))
		.await
		.expect("created");
	let patch = PlacePatch {
		description: Some(Some("Seen through the event feed".to_owned())),
		..PlacePatch::default()
	};
	let updated = within("update", service.update_place(&created.id, &patch))
		.await
		.expect("updated");
	within("delete", service.delete_place(&created.id))
		.await
		.expect("deleted");

	let ours = |event: &ServiceEvent| place_id(event) == Some(created.id.as_str());
	let first = next_event(&mut subscription, ours).await;
	assert_eq!(first.payload, EventPayload::PlaceCreated(created.clone()));
	let second = next_event(&mut subscription, ours).await;
	assert_eq!(second.payload, EventPayload::PlaceUpdated(updated.clone()));
	let third = next_event(&mut subscription, ours).await;
	assert_eq!(third.payload, EventPayload::PlaceDeleted(updated));
	assert!(first.id < second.id && second.id < third.id);
}

#[tokio::test]
async fn a_batch_is_followed_to_completion_and_its_result_read() {
	let (mut subscription, _shutdown) = connected(Arc::new(http_connector())).await;
	let service = service();
	let points: Vec<LlhPoint> = (0..100)
		.map(|index| LlhPoint {
			latitude: 45.0,
			longitude: f64::from(index) / 100.0,
			height: 0.0,
		})
		.collect();
	let request = BatchConversionRequest {
		points: SourcePoints::Llh(points),
		to: Frame::Ecef,
		origin: None,
	};
	let job = within("submit", service.submit_batch(&request))
		.await
		.expect("submitted");

	let ours = |event: &ServiceEvent| job_id(event) == Some(job.id.as_str());
	let mut progress = Vec::new();
	let completed = loop {
		let event = next_event(&mut subscription, ours).await;
		match event.payload {
			EventPayload::JobProgress(job) => progress.push(job.processed),
			EventPayload::JobCompleted(job) => break job,
			other => panic!("unexpected event for the job: {other:?}"),
		}
	};
	assert!(!progress.is_empty(), "no progress before completion");
	assert!(progress.is_sorted(), "{progress:?}");
	assert_eq!(completed.processed, completed.total);
	let result = within("result", service.job_result(&job.id))
		.await
		.expect("result");
	assert_eq!(result.points.len(), 100);
}

#[tokio::test]
async fn a_follower_resuming_after_an_earlier_event_gets_the_later_ones() {
	let (mut subscription, shutdown) = connected(Arc::new(http_connector())).await;
	let service = service();
	let mut places = Vec::new();
	for _ in 0..3 {
		let place = within("create", service.create_place(&unique_place("Replayed")))
			.await
			.expect("created");
		places.push(place);
	}
	let mut ids = Vec::new();
	for place in &places {
		let event = next_event(&mut subscription, |event| {
			place_id(event) == Some(place.id.as_str())
		})
		.await;
		ids.push(event.id);
	}
	shutdown.cancel();

	let resuming = ResumingConnector {
		inner: http_connector(),
		first: Mutex::new(Some(ids[0])),
	};
	let (mut replay, _shutdown) = connected(Arc::new(resuming)).await;
	let ours = |event: &ServiceEvent| {
		places[1..]
			.iter()
			.any(|place| place_id(event) == Some(place.id.as_str()))
	};
	let second = next_event(&mut replay, ours).await;
	let third = next_event(&mut replay, ours).await;
	assert_eq!(second.id, ids[1]);
	assert_eq!(third.id, ids[2]);
	assert_eq!(
		second.payload,
		EventPayload::PlaceCreated(places[1].clone())
	);
	for place in &places {
		within("delete", service.delete_place(&place.id))
			.await
			.expect("deleted");
	}
}

#[tokio::test]
async fn an_id_the_service_cannot_continue_from_yields_reset() {
	// Event ids start at the service's start time in microseconds: 1 is none of them.
	let resuming = ResumingConnector {
		inner: http_connector(),
		first: Mutex::new(Some(1)),
	};
	let (mut subscription, _shutdown) = connected(Arc::new(resuming)).await;
	let signal = within("reset", subscription.recv()).await;
	assert_eq!(signal, Some(FeedSignal::Reset));
}
