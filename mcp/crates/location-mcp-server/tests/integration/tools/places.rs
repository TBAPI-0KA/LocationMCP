//! Place tools through a client of each era.

use std::sync::Arc;

use location_client::{
	error::ServiceError,
	places::{NearbyPlace, NearbyPlaceList, Place, PlaceList},
	problems::{ABOUT_BLANK, PLACE_NAME_TAKEN, ProblemDetails},
	service::MockLocationService,
};
use serde_json::json;

use crate::support::{ERAS, call, connect, error_text, structured};

const ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";

fn eiffel_tower() -> Place {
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
async fn each_tool_answers_with_structured_content_in_both_eras() {
	let mut service = MockLocationService::new();
	service.expect_list_places().returning(|_, _| {
		Ok(PlaceList {
			items: vec![eiffel_tower()],
			next_cursor: Some("MDE5N2YzYTI".to_owned()),
		})
	});
	service.expect_nearby_places().returning(|_| {
		Ok(NearbyPlaceList {
			items: vec![NearbyPlace {
				place: eiffel_tower(),
				distance: 12.5,
			}],
		})
	});
	service
		.expect_create_place()
		.returning(|_| Ok(eiffel_tower()));
	service
		.expect_update_place()
		.returning(|_, _| Ok(eiffel_tower()));
	service.expect_get_place().returning(|_| Ok(eiffel_tower()));
	service.expect_delete_place().returning(|_| Ok(()));
	let service = Arc::new(service);
	let place = serde_json::to_value(eiffel_tower()).unwrap();
	let cases = [
		(
			"list_places",
			json!({ "limit": 1 }),
			json!({ "items": [place], "nextCursor": "MDE5N2YzYTI" }),
		),
		(
			"find_nearby_places",
			json!({ "latitude": 48.8584, "longitude": 2.2945, "radius": 100 }),
			json!({ "items": [{ "place": place, "distance": 12.5 }] }),
		),
		(
			"create_place",
			json!({ "name": "Eiffel Tower", "latitude": 48.8584, "longitude": 2.2945 }),
			place.clone(),
		),
		(
			"update_place",
			json!({ "id": ID, "description": null }),
			place.clone(),
		),
		// A client without elicitation deletes without a question.
		(
			"delete_place",
			json!({ "id": ID }),
			json!({ "deleted": true, "place": place }),
		),
	];
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		for (name, arguments, expected) in &cases {
			let result = call(&client, name, arguments.clone()).await;
			assert_eq!(structured(&result), expected, "{era:?} {name}");
		}
	}
}

#[tokio::test]
async fn a_taken_name_and_an_unknown_id_are_named_in_the_answer() {
	let mut service = MockLocationService::new();
	service
		.expect_create_place()
		.returning(|_| Err(problem(PLACE_NAME_TAKEN, 409)));
	service
		.expect_get_place()
		.returning(|_| Err(problem(ABOUT_BLANK, 404)));
	let service = Arc::new(service);
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		let taken = call(
			&client,
			"create_place",
			json!({ "name": "Eiffel Tower", "latitude": 48.8584, "longitude": 2.2945 }),
		)
		.await;
		assert_eq!(
			error_text(&taken),
			"A place named `Eiffel Tower` already exists.",
			"{era:?}"
		);
		let unknown = call(&client, "delete_place", json!({ "id": ID })).await;
		assert_eq!(
			error_text(&unknown),
			format!("No place with id `{ID}`."),
			"{era:?}"
		);
	}
}
