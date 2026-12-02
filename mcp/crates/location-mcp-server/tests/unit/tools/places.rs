use std::sync::Arc;

use location_client::{
	error::ServiceError,
	places::{
		NearbyPlace, NearbyPlaceList, NearbyQuery, Place, PlaceCreate, PlaceList, PlacePatch,
	},
	problems::{ABOUT_BLANK, PLACE_NAME_TAKEN, ProblemDetails},
	service::MockLocationService,
};
use location_mcp_server::tools::{
	Halt, LinkedPlaces,
	places::{
		DeletePlaceOutput, create_place, delete_place, find_nearby_places, list_places,
		update_place,
	},
};
use rmcp::model::{ElicitResult, ElicitationAction, InputRequest};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::failure;
use crate::elicitation::{
	accepted, answering, canceled, declined, first_round, not_to_be_asked, without_elicitation,
};

const ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";

/// Tool arguments as a client sends them.
fn arguments<T: DeserializeOwned>(value: Value) -> T {
	serde_json::from_value(value).expect("arguments the schema accepts")
}

fn eiffel_tower() -> Place {
	Place {
		id: ID.to_owned(),
		name: "Eiffel Tower".to_owned(),
		description: Some("Wrought-iron lattice tower".to_owned()),
		latitude: 48.8584,
		longitude: 2.2945,
		height: 0.0,
		tags: vec!["landmark".to_owned()],
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:53.589Z".to_owned(),
	}
}

fn problem(problem_type: &str, status: u16) -> ServiceError {
	ServiceError::Problem(ProblemDetails {
		problem_type: problem_type.to_owned(),
		title: "Problem".to_owned(),
		status,
		detail: None,
		errors: Vec::new(),
		job_status: None,
	})
}

#[tokio::test]
async fn a_page_holds_fifty_places_by_default() {
	let mut service = MockLocationService::new();
	service
		.expect_list_places()
		.withf(|limit, cursor| *limit == 50 && cursor.is_none())
		.times(1)
		.returning(|_, _| {
			Ok(PlaceList {
				items: vec![eiffel_tower()],
				next_cursor: None,
			})
		});
	let page = list_places(Arc::new(service), arguments(json!({})))
		.await
		.expect("a page");
	assert_eq!(page.items, [eiffel_tower()]);
	assert_eq!(page.next_cursor, None);
}

#[tokio::test]
async fn a_cursor_passes_through_unchanged_both_ways() {
	let mut service = MockLocationService::new();
	service
		.expect_list_places()
		.withf(|limit, cursor| *limit == 2 && cursor.as_deref() == Some("MDE5N2YzYTI"))
		.times(1)
		.returning(|_, _| {
			Ok(PlaceList {
				items: vec![eiffel_tower()],
				next_cursor: Some("MDE5N2YzYTItNmMxZQ".to_owned()),
			})
		});
	let page = list_places(
		Arc::new(service),
		arguments(json!({ "limit": 2, "cursor": "MDE5N2YzYTI" })),
	)
	.await
	.expect("a page");
	assert_eq!(page.next_cursor.as_deref(), Some("MDE5N2YzYTItNmMxZQ"));
}

#[tokio::test]
async fn a_nearby_search_sends_its_point_radius_and_limit() {
	let expected = NearbyQuery {
		latitude: 48.8584,
		longitude: 2.2945,
		radius: 5000.0,
		limit: 50,
	};
	let found = NearbyPlaceList {
		items: vec![NearbyPlace {
			place: eiffel_tower(),
			distance: 1000.0,
		}],
	};
	let answer = found.clone();
	let mut service = MockLocationService::new();
	service
		.expect_nearby_places()
		.withf(move |query| *query == expected)
		.times(1)
		.returning(move |_| Ok(answer.clone()));
	let result = find_nearby_places(
		Arc::new(service),
		arguments(json!({ "latitude": 48.8584, "longitude": 2.2945, "radius": 5000 })),
	)
	.await;
	assert_eq!(result, Ok(found));
}

#[tokio::test]
async fn a_new_place_has_height_zero_and_no_tags_unless_given() {
	let expected = PlaceCreate {
		name: "Eiffel Tower".to_owned(),
		description: None,
		latitude: 48.8584,
		longitude: 2.2945,
		height: 0.0,
		tags: Vec::new(),
	};
	let mut service = MockLocationService::new();
	service
		.expect_create_place()
		.withf(move |place| *place == expected)
		.times(1)
		.returning(|_| Ok(eiffel_tower()));
	let result = create_place(
		Arc::new(service),
		arguments(json!({ "name": "Eiffel Tower", "latitude": 48.8584, "longitude": 2.2945 })),
	)
	.await;
	assert_eq!(result, Ok(eiffel_tower()));
}

#[tokio::test]
async fn a_taken_name_is_named() {
	let mut service = MockLocationService::new();
	service
		.expect_create_place()
		.times(1)
		.returning(|_| Err(problem(PLACE_NAME_TAKEN, 409)));
	let failure = create_place(
		Arc::new(service),
		arguments(json!({ "name": "Eiffel Tower", "latitude": 48.8584, "longitude": 2.2945 })),
	)
	.await
	.expect_err("a taken name");
	assert_eq!(
		failure.text(),
		"A place named `Eiffel Tower` already exists."
	);
}

#[tokio::test]
async fn an_update_sends_only_the_members_given() {
	let cases = [
		(
			json!({ "id": ID, "name": "Tour Eiffel" }),
			PlacePatch {
				name: Some("Tour Eiffel".to_owned()),
				..PlacePatch::default()
			},
		),
		(
			json!({ "id": ID, "description": null }),
			PlacePatch {
				description: Some(None),
				..PlacePatch::default()
			},
		),
		(
			json!({ "id": ID, "description": "Lattice tower", "height": 330, "tags": [] }),
			PlacePatch {
				description: Some(Some("Lattice tower".to_owned())),
				height: Some(330.0),
				tags: Some(Vec::new()),
				..PlacePatch::default()
			},
		),
	];
	for (call, expected) in cases {
		let mut service = MockLocationService::new();
		service
			.expect_update_place()
			.withf(move |id, patch| id == ID && *patch == expected)
			.times(1)
			.returning(|_, _| Ok(eiffel_tower()));
		let result = update_place(Arc::new(service), arguments(call)).await;
		assert_eq!(result, Ok(eiffel_tower()));
	}
}

#[tokio::test]
async fn an_update_names_an_unknown_id_and_a_taken_name() {
	for (error, expected) in [
		(
			problem(ABOUT_BLANK, 404),
			format!("No place with id `{ID}`."),
		),
		(
			problem(PLACE_NAME_TAKEN, 409),
			"A place named `Arc de Triomphe` already exists.".to_owned(),
		),
	] {
		let mut service = MockLocationService::new();
		service
			.expect_update_place()
			.times(1)
			.returning(move |_, _| Err(error.clone()));
		let failure = update_place(
			Arc::new(service),
			arguments(json!({ "id": ID, "name": "Arc de Triomphe" })),
		)
		.await
		.expect_err("a failure");
		assert_eq!(failure.text(), expected);
	}
}

/// A service that holds the Eiffel Tower, read once; it expects no deletion unless `deletes`.
fn holding_the_tower(deletes: bool) -> Arc<MockLocationService> {
	let mut service = MockLocationService::new();
	service
		.expect_get_place()
		.withf(|id| id == ID)
		.times(1)
		.returning(|_| Ok(eiffel_tower()));
	if deletes {
		service
			.expect_delete_place()
			.withf(|id| id == ID)
			.times(1)
			.returning(|_| Ok(()));
	}
	Arc::new(service)
}

#[tokio::test]
async fn a_confirmed_deletion_answers_the_place_as_it_was() {
	let result = delete_place(
		holding_the_tower(true),
		answering(accepted(json!({ "confirm": true }))),
		arguments(json!({ "id": ID })),
	)
	.await;
	assert_eq!(
		result.expect("a deletion"),
		DeletePlaceOutput {
			deleted: true,
			place: eiffel_tower(),
		}
	);
}

#[tokio::test]
async fn a_deletion_the_user_does_not_confirm_deletes_nothing_and_is_no_error() {
	let answers = [
		declined(),
		canceled(),
		accepted(json!({ "confirm": false })),
		accepted(json!({})),
		ElicitResult::new(ElicitationAction::Accept),
	];
	for answer in answers {
		let result = delete_place(
			holding_the_tower(false),
			answering(answer.clone()),
			arguments(json!({ "id": ID })),
		)
		.await;
		assert_eq!(
			result.expect("an answer"),
			DeletePlaceOutput {
				deleted: false,
				place: eiffel_tower(),
			},
			"{answer:?}"
		);
	}
}

#[tokio::test]
async fn a_client_that_cannot_be_asked_deletes_without_a_question() {
	let result = delete_place(
		holding_the_tower(true),
		without_elicitation(),
		arguments(json!({ "id": ID })),
	)
	.await;
	assert_eq!(
		result.expect("a deletion"),
		DeletePlaceOutput {
			deleted: true,
			place: eiffel_tower(),
		}
	);
}

#[tokio::test]
async fn a_modern_client_is_asked_to_confirm_with_the_place_named_before_anything_is_deleted() {
	let halt = delete_place(
		holding_the_tower(false),
		first_round(),
		arguments(json!({ "id": ID })),
	)
	.await
	.expect_err("a question");
	let Halt::Question(result) = halt else {
		panic!("a question: {halt:?}");
	};
	let requests = result.input_requests.expect("input requests");
	let Some(InputRequest::Elicitation(request)) = requests.get("confirm") else {
		panic!("the confirmation: {requests:?}");
	};
	let request = serde_json::to_value(&request.params).expect("a request");
	assert!(
		request["message"]
			.as_str()
			.is_some_and(|message| message.contains("`Eiffel Tower`")),
		"{request}"
	);
	assert_eq!(
		request["requestedSchema"]["properties"]["confirm"]["type"],
		"boolean"
	);
}

#[tokio::test]
async fn a_deletion_of_an_unknown_id_names_it_without_a_question_and_deletes_nothing() {
	// No deletion is expected: the place is read first, and the read fails.
	let mut service = MockLocationService::new();
	service
		.expect_get_place()
		.times(1)
		.returning(|_| Err(problem(ABOUT_BLANK, 404)));
	let failure = failure(
		delete_place(
			Arc::new(service),
			not_to_be_asked(),
			arguments(json!({ "id": ID })),
		)
		.await,
	);
	assert_eq!(failure.text(), format!("No place with id `{ID}`."));
}

#[tokio::test]
async fn a_deletion_that_loses_a_race_names_the_id() {
	let mut service = MockLocationService::new();
	service
		.expect_get_place()
		.times(1)
		.returning(|_| Ok(eiffel_tower()));
	service
		.expect_delete_place()
		.times(1)
		.returning(|_| Err(problem(ABOUT_BLANK, 404)));
	let failure = failure(
		delete_place(
			Arc::new(service),
			without_elicitation(),
			arguments(json!({ "id": ID })),
		)
		.await,
	);
	assert_eq!(failure.text(), format!("No place with id `{ID}`."));
}

fn arc_de_triomphe() -> Place {
	Place {
		id: "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91".to_owned(),
		name: "Arc de Triomphe".to_owned(),
		..eiffel_tower()
	}
}

#[test]
fn a_created_or_updated_place_links_itself() {
	let place = eiffel_tower();
	assert_eq!(place.linked_places(), [&place]);
}

#[test]
fn a_page_links_each_of_its_places() {
	let page = PlaceList {
		items: vec![eiffel_tower(), arc_de_triomphe()],
		next_cursor: Some("MDE5N2YzYTI".to_owned()),
	};
	assert_eq!(page.linked_places(), [&page.items[0], &page.items[1]]);
}

#[test]
fn a_nearby_search_links_each_place_found() {
	let found = NearbyPlaceList {
		items: vec![
			NearbyPlace {
				place: eiffel_tower(),
				distance: 10.0,
			},
			NearbyPlace {
				place: arc_de_triomphe(),
				distance: 2000.0,
			},
		],
	};
	assert_eq!(
		found.linked_places(),
		[&found.items[0].place, &found.items[1].place]
	);
}
