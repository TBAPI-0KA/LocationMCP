use location_client::{
	error::ServiceError,
	places::{Place, PlaceList},
	service::MockLocationService,
};
use location_mcp_server::{
	resources::completion::{SCAN_LIMIT, complete, place_ids},
	tools::errors::SERVICE_UNAVAILABLE,
};
use rmcp::model::{ArgumentInfo, CompleteRequestParams, ErrorCode, Reference};

fn place(index: usize, name: &str) -> Place {
	Place {
		id: format!("0197f3a2-6c1e-7b52-9d4a-{index:012x}"),
		name: name.to_owned(),
		description: None,
		latitude: 0.0,
		longitude: 0.0,
		height: 0.0,
		tags: Vec::new(),
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:53.589Z".to_owned(),
	}
}

fn request(reference: Reference, argument: &str, value: &str) -> CompleteRequestParams {
	CompleteRequestParams::new(reference, ArgumentInfo::new(argument, value))
}

fn place_id_request(value: &str) -> CompleteRequestParams {
	request(
		Reference::for_resource("location://places/{id}"),
		"id",
		value,
	)
}

#[test]
fn a_name_matches_by_its_start_regardless_of_case() {
	let places = [
		place(1, "Louvre"),
		place(2, "Big Ben"),
		place(3, "louvre Pyramid"),
	];
	let completion = place_ids(&places, "LOU");
	assert_eq!(
		completion.values,
		[places[0].id.clone(), places[2].id.clone()]
	);
	assert_eq!(completion.total, None);
	assert_eq!(completion.has_more, None);
}

#[test]
fn an_id_matches_by_its_start() {
	let places = [place(1, "Louvre"), place(0xab, "Big Ben")];
	let completion = place_ids(&places, "0197f3a2-6c1e-7b52-9d4a-0000000000a");
	assert_eq!(completion.values, [places[1].id.clone()]);
}

#[test]
fn matches_are_sorted_by_name_then_id() {
	let places = [
		place(3, "Pont Neuf"),
		place(2, "Panthéon"),
		place(1, "Pont Neuf"),
	];
	let completion = place_ids(&places, "p");
	assert_eq!(
		completion.values,
		[
			places[1].id.clone(),
			places[2].id.clone(),
			places[0].id.clone()
		]
	);
}

#[test]
fn more_than_a_hundred_matches_are_cut_with_a_total() {
	let places: Vec<Place> = (0..150)
		.map(|index| place(index, &format!("Place {index:03}")))
		.collect();
	let completion = place_ids(&places, "place");
	assert_eq!(completion.values.len(), 100);
	assert_eq!(completion.values[0], places[0].id);
	assert_eq!(completion.values[99], places[99].id);
	assert_eq!(completion.total, Some(150));
	assert_eq!(completion.has_more, Some(true));
}

#[tokio::test]
async fn anything_but_the_place_id_completes_to_nothing_without_the_service() {
	// The mock has no expectations: a call to the service would fail the test.
	let service = MockLocationService::new();
	let requests = [
		request(
			Reference::for_resource("location://jobs/{id}"),
			"id",
			"0197",
		),
		request(
			Reference::for_resource("location://places/{id}"),
			"name",
			"Lou",
		),
		request(Reference::for_prompt("explore-place"), "id", "0197"),
	];
	for request in requests {
		let result = complete(&service, &request).await.expect("a completion");
		assert!(result.completion.values.is_empty(), "{request:?}");
	}
}

#[tokio::test]
async fn the_place_id_completes_over_every_page_of_places() {
	let mut service = MockLocationService::new();
	service
		.expect_list_places()
		.withf(|limit, cursor| *limit == 100 && cursor.is_none())
		.times(1)
		.returning(|_, _| {
			Ok(PlaceList {
				items: vec![place(1, "Big Ben")],
				next_cursor: Some("second".to_owned()),
			})
		});
	service
		.expect_list_places()
		.withf(|_, cursor| cursor.as_deref() == Some("second"))
		.times(1)
		.returning(|_, _| {
			Ok(PlaceList {
				items: vec![place(2, "Louvre")],
				next_cursor: None,
			})
		});
	let result = complete(&service, &place_id_request("lou"))
		.await
		.expect("a completion");
	assert_eq!(result.completion.values, [place(2, "Louvre").id]);
}

#[tokio::test]
async fn the_scan_stops_after_a_thousand_places() {
	let mut service = MockLocationService::new();
	let mut served = 0;
	service
		.expect_list_places()
		.times(SCAN_LIMIT / 100)
		.returning(move |limit, _| {
			let items = (served..served + limit as usize)
				.map(|index| place(index, "Louvre"))
				.collect();
			served += limit as usize;
			Ok(PlaceList {
				items,
				next_cursor: Some(format!("after-{served}")),
			})
		});
	let result = complete(&service, &place_id_request("lou"))
		.await
		.expect("a completion");
	assert_eq!(result.completion.total, Some(1000));
}

#[tokio::test]
async fn a_completion_while_the_service_is_down_is_an_internal_error() {
	let mut service = MockLocationService::new();
	service
		.expect_list_places()
		.returning(|_, _| Err(ServiceError::Unavailable));
	let error = complete(&service, &place_id_request("lou"))
		.await
		.expect_err("the service is down");
	assert_eq!(error.code, ErrorCode::INTERNAL_ERROR);
	assert_eq!(error.message, SERVICE_UNAVAILABLE);
}
