//! The resource surface through a client of each era: listing and pagination, templates, reads
//! and their errors, completion, cache hints, and the links in the place tools' results.

use std::{collections::HashSet, sync::Arc};

use location_client::{
	coordinates::Frame,
	error::ServiceError,
	jobs::{Job, JobResult, JobStatus},
	places::{NearbyPlace, NearbyPlaceList, Place, PlaceList},
	problems::{ABOUT_BLANK, JOB_NOT_COMPLETED, ProblemDetails, VALIDATION_ERROR},
	service::MockLocationService,
};
use location_mcp_server::{LISTING_TTL_MS, LIVE_TTL_MS, tools::errors::SERVICE_UNAVAILABLE};
use rmcp::{
	ErrorData, ServiceError as ClientError,
	model::{
		ArgumentInfo, CacheScope, CompleteRequestParams, CompletionInfo, ErrorCode,
		ListResourcesResult, PaginatedRequestParams, ReadResourceRequestParams, ReadResourceResult,
		Reference, ResourceContents,
	},
};
use serde_json::{Value, json};

use crate::support::{
	Client, ERAS, Era, call, connect, connect_without_service, links, structured, within,
};

const JOB_ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91";

fn place(index: usize, name: &str) -> Place {
	Place {
		id: format!("0197f3a2-6c1e-7b52-9d4a-{index:012x}"),
		name: name.to_owned(),
		description: None,
		latitude: 48.8606,
		longitude: 2.3376,
		height: 0.0,
		tags: Vec::new(),
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-15T10:00:00.000Z".to_owned(),
	}
}

fn louvre() -> Place {
	place(1, "Louvre")
}

fn place_uri(place: &Place) -> String {
	format!("location://places/{}", place.id)
}

fn job(status: JobStatus) -> Job {
	Job {
		id: JOB_ID.to_owned(),
		status,
		from: Frame::Llh,
		to: Frame::Ecef,
		origin: None,
		total: 10,
		processed: 4,
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:54.000Z".to_owned(),
		started_at: None,
		finished_at: None,
		error: None,
	}
}

fn problem(problem_type: &str, status: u16, job_status: Option<JobStatus>) -> ServiceError {
	ServiceError::Problem(ProblemDetails {
		problem_type: problem_type.to_owned(),
		title: "Problem".to_owned(),
		status,
		detail: None,
		errors: Vec::new(),
		job_status,
	})
}

async fn list(client: &Client, cursor: Option<&str>) -> Result<ListResourcesResult, ErrorData> {
	let request =
		cursor.map(|cursor| PaginatedRequestParams::default().with_cursor(Some(cursor.to_owned())));
	match within("list resources", client.list_resources(request)).await {
		Ok(result) => Ok(result),
		Err(ClientError::McpError(error)) => Err(error),
		Err(error) => panic!("list resources: {error}"),
	}
}

async fn read(client: &Client, uri: &str) -> Result<ReadResourceResult, ErrorData> {
	match within(
		uri,
		client.read_resource(ReadResourceRequestParams::new(uri)),
	)
	.await
	{
		Ok(result) => Ok(result),
		Err(ClientError::McpError(error)) => Err(error),
		Err(error) => panic!("read {uri}: {error}"),
	}
}

async fn complete(client: &Client, template: &str, value: &str) -> CompletionInfo {
	let request = CompleteRequestParams::new(
		Reference::for_resource(template),
		ArgumentInfo::new("id", value),
	);
	within("complete", client.complete(request))
		.await
		.expect("a completion")
		.completion
}

/// The only content of a read, parsed, after checking its URI and MIME type.
fn json_content(result: &ReadResourceResult, uri: &str) -> Value {
	let [
		ResourceContents::TextResourceContents {
			uri: content_uri,
			mime_type,
			text,
			..
		},
	] = result.contents.as_slice()
	else {
		panic!("expected one text content, got {:?}", result.contents);
	};
	assert_eq!(content_uri, uri);
	assert_eq!(mime_type.as_deref(), Some("application/json"));
	serde_json::from_str(text).expect("the text is JSON")
}

#[tokio::test]
async fn both_eras_declare_subscribable_resources_and_completions() {
	for era in ERAS {
		let client = connect_without_service(era).await;
		let info = client.peer_info().expect("server peer info");
		let resources = info.capabilities.resources.clone().expect("resources");
		assert_eq!(resources.subscribe, Some(true), "{era:?}");
		assert_eq!(resources.list_changed, Some(true), "{era:?}");
		assert!(info.capabilities.completions.is_some(), "{era:?}");
	}
}

#[tokio::test]
async fn places_are_listed_fifty_at_a_time_without_repeats() {
	let places: Vec<Place> = (0..60)
		.map(|index| place(index, &format!("Place {index}")))
		.collect();
	let mut service = MockLocationService::new();
	let (first, second) = (places[..50].to_vec(), places[50..].to_vec());
	service
		.expect_list_places()
		.withf(|limit, cursor| *limit == 50 && cursor.is_none())
		.returning(move |_, _| {
			Ok(PlaceList {
				items: first.clone(),
				next_cursor: Some("MDE5N2YzYTI".to_owned()),
			})
		});
	service
		.expect_list_places()
		.withf(|limit, cursor| *limit == 50 && cursor.as_deref() == Some("MDE5N2YzYTI"))
		.returning(move |_, _| {
			Ok(PlaceList {
				items: second.clone(),
				next_cursor: None,
			})
		});
	let service = Arc::new(service);
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		let page = list(&client, None).await.expect("the first page");
		let cursor = page.next_cursor.clone().expect("a next cursor");
		let rest = list(&client, Some(&cursor)).await.expect("the second page");
		assert_eq!(
			(page.resources.len(), rest.resources.len()),
			(50, 10),
			"{era:?}"
		);
		assert_eq!(rest.next_cursor, None);
		let uris: HashSet<&str> = page
			.resources
			.iter()
			.chain(&rest.resources)
			.map(|resource| resource.uri.as_str())
			.collect();
		assert_eq!(uris.len(), 60);
		let listed = &page.resources[0];
		assert_eq!(listed.uri, place_uri(&places[0]));
		assert_eq!(listed.name, "Place 0");
		assert_eq!(listed.mime_type.as_deref(), Some("application/json"));
		let annotations = listed.annotations.as_ref().expect("annotations");
		assert_eq!(
			annotations.last_modified.as_deref(),
			Some("2026-03-15T10:00:00.000Z")
		);
	}
}

#[tokio::test]
async fn a_cursor_the_service_cannot_decode_is_invalid_params() {
	let mut service = MockLocationService::new();
	service
		.expect_list_places()
		.returning(|_, _| Err(problem(VALIDATION_ERROR, 400, None)));
	let service = Arc::new(service);
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		let error = list(&client, Some("bogus"))
			.await
			.expect_err("an invalid cursor");
		assert_eq!(error.code, ErrorCode::INVALID_PARAMS, "{era:?}");
	}
}

#[tokio::test]
async fn the_three_templates_are_listed_alike_in_both_eras_and_match_their_snapshot() {
	let mut listings = Vec::new();
	for era in ERAS {
		let client = connect_without_service(era).await;
		let templates = within("list templates", client.list_all_resource_templates())
			.await
			.expect("template listing");
		listings.push(templates);
	}
	assert_eq!(listings[0], listings[1]);
	insta::assert_json_snapshot!("resource_template_listing", listings[0]);
}

#[tokio::test]
async fn modern_clients_may_cache_templates_for_five_minutes_and_live_data_not_at_all() {
	let mut service = MockLocationService::new();
	service.expect_list_places().returning(|_, _| {
		Ok(PlaceList {
			items: vec![louvre()],
			next_cursor: None,
		})
	});
	service.expect_get_place().returning(|_| Ok(louvre()));
	let service = Arc::new(service);
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		let templates = within("list templates", client.list_resource_templates(None))
			.await
			.expect("template listing");
		let listing = list(&client, None).await.expect("a listing");
		let reading = read(&client, &place_uri(&louvre())).await.expect("a place");
		let hints = [
			(templates.ttl_ms, templates.cache_scope),
			(listing.ttl_ms, listing.cache_scope),
			(reading.ttl_ms, reading.cache_scope),
		];
		let expected = match era {
			Era::Modern => [
				(Some(LISTING_TTL_MS), Some(CacheScope::Public)),
				(Some(LIVE_TTL_MS), Some(CacheScope::Public)),
				(Some(LIVE_TTL_MS), Some(CacheScope::Public)),
			],
			Era::Legacy => [(None, None); 3],
		};
		assert_eq!(hints, expected, "{era:?}");
	}
}

#[tokio::test]
async fn a_place_a_job_and_a_result_are_read_as_json() {
	let points = JobResult { points: Vec::new() };
	let mut service = MockLocationService::new();
	service.expect_get_place().returning(|_| Ok(louvre()));
	service
		.expect_get_job()
		.returning(|_| Ok(job(JobStatus::Running)));
	service
		.expect_job_result()
		.returning(move |_| Ok(points.clone()));
	let service = Arc::new(service);
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		let uri = place_uri(&louvre());
		let place = json_content(&read(&client, &uri).await.expect("a place"), &uri);
		assert_eq!(
			(&place["id"], &place["name"]),
			(&json!(louvre().id), &json!("Louvre"))
		);
		let uri = format!("location://jobs/{JOB_ID}");
		let job = json_content(&read(&client, &uri).await.expect("a job"), &uri);
		assert_eq!(
			(&job["status"], &job["processed"], &job["total"]),
			(&json!("running"), &json!(4), &json!(10)),
			"{era:?}"
		);
		let uri = format!("location://jobs/{JOB_ID}/result");
		let result = json_content(&read(&client, &uri).await.expect("a result"), &uri);
		assert_eq!(result, json!({ "points": [] }));
	}
}

#[tokio::test]
async fn an_unknown_place_or_a_malformed_uri_is_not_found_with_its_uri() {
	let mut service = MockLocationService::new();
	service
		.expect_get_place()
		.returning(|_| Err(problem(ABOUT_BLANK, 404, None)));
	let service = Arc::new(service);
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		for uri in [place_uri(&louvre()), "location://nowhere/1".to_owned()] {
			let error = read(&client, &uri).await.expect_err("not found");
			let expected = match era {
				Era::Modern => ErrorCode::INVALID_PARAMS,
				Era::Legacy => ErrorCode::RESOURCE_NOT_FOUND,
			};
			assert_eq!(error.code, expected, "{era:?} {uri}");
			assert_eq!(error.data, Some(json!({ "uri": uri })), "{era:?}");
		}
	}
}

#[tokio::test]
async fn the_result_of_a_running_job_is_invalid_params_naming_its_status() {
	let mut service = MockLocationService::new();
	service
		.expect_job_result()
		.returning(|_| Err(problem(JOB_NOT_COMPLETED, 409, Some(JobStatus::Running))));
	let service = Arc::new(service);
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		let error = read(&client, &format!("location://jobs/{JOB_ID}/result"))
			.await
			.expect_err("no result yet");
		assert_eq!(error.code, ErrorCode::INVALID_PARAMS, "{era:?}");
		assert!(error.message.contains("running"), "{}", error.message);
	}
}

#[tokio::test]
async fn reads_and_listings_answer_a_fixed_sentence_while_the_service_is_down() {
	let mut service = MockLocationService::new();
	service
		.expect_list_places()
		.returning(|_, _| Err(ServiceError::Unavailable));
	service
		.expect_get_place()
		.returning(|_| Err(ServiceError::Timeout));
	let service = Arc::new(service);
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		let listing = list(&client, None).await.expect_err("the service is down");
		let reading = read(&client, &place_uri(&louvre()))
			.await
			.expect_err("the service is down");
		for error in [listing, reading] {
			assert_eq!(error.code, ErrorCode::INTERNAL_ERROR, "{era:?}");
			assert_eq!(error.message, SERVICE_UNAVAILABLE);
			assert!(!error.message.contains("127.0.0.1") && !error.message.contains("http"));
		}
	}
}

#[tokio::test]
async fn the_place_id_completes_from_names_and_ids_and_job_ids_do_not() {
	let mut places: Vec<Place> = (100..250)
		.map(|index| place(index, &format!("Museum {index}")))
		.collect();
	places.push(louvre());
	let mut service = MockLocationService::new();
	service.expect_list_places().returning(move |_, _| {
		Ok(PlaceList {
			items: places.clone(),
			next_cursor: None,
		})
	});
	let service = Arc::new(service);
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		let by_name = complete(&client, "location://places/{id}", "lou").await;
		assert_eq!(by_name.values, [louvre().id], "{era:?}");
		let by_id = complete(&client, "location://places/{id}", &louvre().id[..35]).await;
		assert_eq!(by_id.values, [louvre().id], "{era:?}");
		let many = complete(&client, "location://places/{id}", "museum").await;
		assert_eq!(many.values.len(), 100, "{era:?}");
		assert_eq!(
			(many.total, many.has_more),
			(Some(150), Some(true)),
			"{era:?}"
		);
		let jobs = complete(&client, "location://jobs/{id}", "0197").await;
		assert!(jobs.values.is_empty(), "{era:?}");
	}
}

#[tokio::test]
async fn the_place_tools_link_each_place_they_return() {
	let found = NearbyPlaceList {
		items: vec![
			NearbyPlace {
				place: louvre(),
				distance: 10.0,
			},
			NearbyPlace {
				place: place(2, "Pont Neuf"),
				distance: 900.0,
			},
		],
	};
	let mut service = MockLocationService::new();
	service.expect_list_places().returning(|_, _| {
		Ok(PlaceList {
			items: vec![louvre(), place(2, "Pont Neuf"), place(3, "Panthéon")],
			next_cursor: None,
		})
	});
	service
		.expect_nearby_places()
		.returning(move |_| Ok(found.clone()));
	service.expect_create_place().returning(|_| Ok(louvre()));
	service.expect_update_place().returning(|_, _| Ok(louvre()));
	service.expect_get_place().returning(|_| Ok(louvre()));
	service.expect_delete_place().returning(|_| Ok(()));
	let service = Arc::new(service);
	let cases = [
		("list_places", json!({}), vec![1, 2, 3]),
		(
			"find_nearby_places",
			json!({ "latitude": 48.86, "longitude": 2.34, "radius": 1000 }),
			vec![1, 2],
		),
		(
			"create_place",
			json!({ "name": "Louvre", "latitude": 48.8606, "longitude": 2.3376 }),
			vec![1],
		),
		(
			"update_place",
			json!({ "id": louvre().id, "tags": [] }),
			vec![1],
		),
		("delete_place", json!({ "id": louvre().id }), vec![]),
	];
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		for (name, arguments, linked) in &cases {
			let result = call(&client, name, arguments.clone()).await;
			structured(&result);
			let uris: Vec<&str> = links(&result)
				.iter()
				.map(|link| link.uri.as_str())
				.collect();
			let expected: Vec<String> = linked
				.iter()
				.map(|index| format!("location://places/0197f3a2-6c1e-7b52-9d4a-{index:012x}"))
				.collect();
			assert_eq!(uris, expected, "{era:?} {name}");
			for link in links(&result) {
				assert_eq!(link.mime_type.as_deref(), Some("application/json"));
				assert!(link.description.is_some(), "{name}");
			}
		}
	}
}
