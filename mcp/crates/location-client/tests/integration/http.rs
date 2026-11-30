//! `HttpLocationService` against the service instance on 127.0.0.1:43263, and against sockets
//! that never answer.

use std::{net::SocketAddr, time::Duration};

use location_client::{
	conversions::{
		BatchConversionRequest, ConversionRequest, ConvertedPoint, SourcePoint, SourcePoints,
	},
	coordinates::{Frame, LlhPoint},
	error::ServiceError,
	http::HttpLocationService,
	jobs::JobStatus,
	measurements::{AreaRequest, DestinationRequest, DistanceMethod, DistanceRequest},
	places::{NearbyQuery, Place, PlacePatch},
	problems::{
		ABOUT_BLANK, ErrorLocation, JOB_NOT_COMPLETED, PLACE_NAME_TAKEN, ProblemDetails,
		VALIDATION_ERROR,
	},
	service::LocationService,
};

use crate::support::{client, service, unique_place, within};

const EQUATOR_ORIGIN: LlhPoint = LlhPoint {
	latitude: 0.0,
	longitude: 0.0,
	height: 0.0,
};
const EQUATOR_ONE_DEGREE_EAST: LlhPoint = LlhPoint {
	latitude: 0.0,
	longitude: 1.0,
	height: 0.0,
};
/// A degree of longitude along the equator of WGS 84, in meters.
const DEGREE_AT_EQUATOR: f64 = 111_319.490_793_273_57;
const NO_SUCH_ID: &str = "00000000-0000-7000-8000-000000000000";

fn problem<T: std::fmt::Debug>(result: Result<T, ServiceError>) -> ProblemDetails {
	match result {
		Err(ServiceError::Problem(problem)) => problem,
		other => panic!("expected a problem, got {other:?}"),
	}
}

fn near(actual: f64, expected: f64, tolerance: f64) -> bool {
	(actual - expected).abs() <= tolerance
}

/// A client of a port where nothing listens: any request it sends fails as unavailable.
fn unreachable_client() -> (HttpLocationService, SocketAddr) {
	let address = std::net::TcpListener::bind("127.0.0.1:0")
		.and_then(|listener| listener.local_addr())
		.expect("a free port");
	let base_url = format!("http://{address}").parse().expect("URL");
	(client(base_url, Duration::from_secs(5)), address)
}

#[tokio::test]
async fn converts_a_point_between_frames() {
	let request = ConversionRequest {
		point: SourcePoint::Llh(EQUATOR_ORIGIN),
		to: Frame::Ecef,
		origin: None,
	};
	let result = within("convert", service().convert(&request))
		.await
		.expect("conversion");
	let ConvertedPoint::Ecef(point) = result.point else {
		panic!("expected an ECEF point, got {:?}", result.point);
	};
	assert!(near(point.x, 6_378_137.0, 1e-6), "{point:?}");
	assert!(
		near(point.y, 0.0, 1e-6) && near(point.z, 0.0, 1e-6),
		"{point:?}"
	);
}

#[tokio::test]
async fn measures_a_distance_a_destination_and_an_area() {
	let service = service();
	let distance = within(
		"distance",
		service.distance(&DistanceRequest {
			from: EQUATOR_ORIGIN,
			to: EQUATOR_ONE_DEGREE_EAST,
			method: DistanceMethod::Geodesic,
		}),
	)
	.await
	.expect("distance");
	assert!(
		near(distance.distance, DEGREE_AT_EQUATOR, 1e-3),
		"{distance:?}"
	);
	assert_eq!(distance.method, DistanceMethod::Geodesic);
	assert!(near(
		distance.initial_azimuth.expect("an azimuth"),
		90.0,
		1e-9
	));

	let chord = within(
		"chord",
		service.distance(&DistanceRequest {
			from: EQUATOR_ORIGIN,
			to: EQUATOR_ONE_DEGREE_EAST,
			method: DistanceMethod::Chord,
		}),
	)
	.await
	.expect("chord");
	assert_eq!(chord.initial_azimuth, None);

	let destination = within(
		"destination",
		service.destination(&DestinationRequest {
			origin: EQUATOR_ORIGIN,
			azimuth: 90.0,
			distance: DEGREE_AT_EQUATOR,
		}),
	)
	.await
	.expect("destination");
	assert!(
		near(destination.point.longitude, 1.0, 1e-9),
		"{destination:?}"
	);
	assert!(
		near(destination.final_azimuth, 90.0, 1e-9),
		"{destination:?}"
	);

	let area = within(
		"area",
		service.area(&AreaRequest {
			vertices: vec![
				EQUATOR_ORIGIN,
				EQUATOR_ONE_DEGREE_EAST,
				LlhPoint {
					latitude: 1.0,
					longitude: 0.0,
					height: 0.0,
				},
			],
		}),
	)
	.await
	.expect("area");
	assert!(area.area > 6.0e9 && area.area < 6.4e9, "{area:?}");
	assert!(area.perimeter > 3.0 * DEGREE_AT_EQUATOR, "{area:?}");
}

/// Pages through the places until the one with `id` shows up.
async fn find_listed(service: &impl LocationService, id: &str) -> Option<Place> {
	let mut cursor = None;
	loop {
		let page = within("list", service.list_places(100, cursor))
			.await
			.expect("page");
		if let Some(place) = page.items.into_iter().find(|place| place.id == id) {
			return Some(place);
		}
		cursor = Some(page.next_cursor?);
	}
}

#[tokio::test]
async fn a_place_round_trips_through_every_place_method() {
	let service = service();
	let new_place = unique_place("Round trip");
	let created = within("create", service.create_place(&new_place))
		.await
		.expect("created");
	assert_eq!(created.name, new_place.name);
	assert_eq!(created.description, None);
	assert_eq!(created.tags, new_place.tags);
	let read = within("read", service.get_place(&created.id))
		.await
		.expect("read");
	assert_eq!(read, created);

	let described = within(
		"describe",
		service.update_place(
			&created.id,
			&PlacePatch {
				description: Some(Some("A synthetic test place".to_owned())),
				..PlacePatch::default()
			},
		),
	)
	.await
	.expect("described");
	assert_eq!(
		described.description.as_deref(),
		Some("A synthetic test place")
	);
	let renamed_to = format!("{} renamed", new_place.name);
	let renamed = within(
		"rename",
		service.update_place(
			&created.id,
			&PlacePatch {
				name: Some(renamed_to.clone()),
				..PlacePatch::default()
			},
		),
	)
	.await
	.expect("renamed");
	assert_eq!(renamed.name, renamed_to);
	assert_eq!(
		renamed.description, described.description,
		"an absent description stays"
	);
	let cleared = within(
		"clear",
		service.update_place(
			&created.id,
			&PlacePatch {
				description: Some(None),
				..PlacePatch::default()
			},
		),
	)
	.await
	.expect("cleared");
	assert_eq!(cleared.description, None);
	let read = within("read", service.get_place(&created.id))
		.await
		.expect("read");
	assert_eq!(read, cleared);
	assert_eq!(
		find_listed(&service, &created.id).await,
		Some(cleared.clone())
	);

	let nearby = within(
		"nearby",
		service.nearby_places(&NearbyQuery {
			latitude: new_place.latitude,
			longitude: new_place.longitude,
			radius: 1.0,
			limit: 10,
		}),
	)
	.await
	.expect("nearby");
	let found = &nearby.items[0];
	assert_eq!(found.place, cleared);
	assert!(found.distance < 1e-3, "{found:?}");

	within("delete", service.delete_place(&created.id))
		.await
		.expect("deleted");
	let gone = problem(within("read", service.get_place(&created.id)).await);
	assert_eq!(gone.status, 404);
}

#[tokio::test]
async fn an_invalid_request_lists_each_invalid_field() {
	let service = service();
	let request = ConversionRequest {
		point: SourcePoint::Llh(LlhPoint {
			latitude: 91.0,
			longitude: 0.0,
			height: 0.0,
		}),
		to: Frame::Ecef,
		origin: None,
	};
	let body = problem(within("convert", service.convert(&request)).await);
	assert_eq!(body.problem_type, VALIDATION_ERROR);
	assert_eq!(body.status, 400);
	let locations: Vec<&ErrorLocation> = body.errors.iter().map(|item| &item.location).collect();
	assert_eq!(
		locations,
		[&ErrorLocation::Pointer("#/point/latitude".to_owned())]
	);

	let query = problem(within("list", service.list_places(0, None)).await);
	assert_eq!(query.problem_type, VALIDATION_ERROR);
	let locations: Vec<&ErrorLocation> = query.errors.iter().map(|item| &item.location).collect();
	assert_eq!(locations, [&ErrorLocation::Parameter("limit".to_owned())]);
}

#[tokio::test]
async fn a_missing_place_is_not_found() {
	let service = service();
	assert_eq!(
		problem(within("read", service.get_place(NO_SUCH_ID)).await).status,
		404
	);
	let patch = PlacePatch {
		name: Some("Nowhere".to_owned()),
		..PlacePatch::default()
	};
	let update = problem(within("update", service.update_place(NO_SUCH_ID, &patch)).await);
	assert_eq!(update.status, 404);
	assert_eq!(
		problem(within("delete", service.delete_place(NO_SUCH_ID)).await).status,
		404
	);
	assert_eq!(
		problem(within("job", service.get_job(NO_SUCH_ID)).await).status,
		404
	);
}

#[tokio::test]
async fn a_taken_name_conflicts_regardless_of_case() {
	let service = service();
	let first = unique_place("Taken");
	let created = within("create", service.create_place(&first))
		.await
		.expect("created");
	let mut second = unique_place("Taken");
	second.name = first.name.to_uppercase();
	let conflict = problem(within("create again", service.create_place(&second)).await);
	within("delete", service.delete_place(&created.id))
		.await
		.expect("deleted");
	assert_eq!(conflict.status, 409);
	assert_eq!(conflict.problem_type, PLACE_NAME_TAKEN);
}

#[tokio::test]
async fn an_id_cannot_reach_another_path() {
	let id = "../../../health";
	let body = problem(within("read", service().get_place(id)).await);
	assert_eq!(body.problem_type, VALIDATION_ERROR);
	assert_eq!(
		body.errors[0].location,
		ErrorLocation::Parameter("id".to_owned())
	);
}

#[tokio::test]
async fn a_dot_id_is_not_found_without_a_request() {
	// A request would fail as unavailable, so a 404 proves none was sent.
	let (unreachable, _) = unreachable_client();
	let patch = PlacePatch {
		name: Some("Renamed".to_owned()),
		..PlacePatch::default()
	};
	for id in [".", ".."] {
		let problems = [
			problem(within("read", unreachable.get_place(id)).await),
			problem(within("update", unreachable.update_place(id, &patch)).await),
			problem(within("delete", unreachable.delete_place(id)).await),
			problem(within("read job", unreachable.get_job(id)).await),
			problem(within("result", unreachable.job_result(id)).await),
			problem(within("cancel", unreachable.cancel_job(id)).await),
		];
		for problem in problems {
			assert_eq!(problem.status, 404, "{id}: {problem:?}");
			assert_eq!(problem.problem_type, ABOUT_BLANK, "{id}: {problem:?}");
		}
	}
}

#[tokio::test]
async fn a_batch_job_is_cancelled_and_has_no_result() {
	let service = service();
	let points = (0..100)
		.map(|index| LlhPoint {
			latitude: f64::from(index) / 10.0,
			longitude: 2.0,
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
	assert_eq!(job.status, JobStatus::Queued);
	assert_eq!(job.total, 100);
	let cancelled = within("cancel", service.cancel_job(&job.id))
		.await
		.expect("cancelled");
	assert_eq!(cancelled.status, JobStatus::Cancelled);
	let again = within("cancel again", service.cancel_job(&job.id))
		.await
		.expect("cancelled again");
	assert_eq!(again.status, JobStatus::Cancelled);
	let read = within("read", service.get_job(&job.id))
		.await
		.expect("read");
	assert_eq!(read.status, JobStatus::Cancelled);
	let result = problem(within("result", service.job_result(&job.id)).await);
	assert_eq!(result.status, 409);
	assert_eq!(result.problem_type, JOB_NOT_COMPLETED);
	assert_eq!(result.job_status, Some(JobStatus::Cancelled));
}

#[tokio::test]
async fn an_unreachable_service_is_unavailable_and_unnamed() {
	let (unreachable, address) = unreachable_client();
	let error = within("read", unreachable.get_place(NO_SUCH_ID))
		.await
		.unwrap_err();
	assert_eq!(error, ServiceError::Unavailable);
	let text = error.to_string();
	assert!(
		!text.contains("127.0.0.1") && !text.contains(&address.port().to_string()),
		"{text}"
	);
}

#[tokio::test]
async fn a_silent_service_times_out() {
	// Connections complete in the backlog, and nothing ever answers them.
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
		.await
		.expect("bind");
	let base_url = format!("http://{}", listener.local_addr().expect("address"))
		.parse()
		.expect("URL");
	let silent = client(base_url, Duration::from_millis(300));
	let error = within("read", silent.get_place(NO_SUCH_ID))
		.await
		.unwrap_err();
	assert_eq!(error, ServiceError::Timeout);
}
