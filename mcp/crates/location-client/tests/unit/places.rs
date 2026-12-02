use location_client::places::{
	NearbyPlaceList, NearbyQuery, Place, PlaceCreate, PlaceList, PlacePatch,
};
use serde_json::{Value, json};

fn place_json() -> Value {
	json!({
		"id": "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90",
		"name": "Eiffel Tower",
		"latitude": 48.8584,
		"longitude": 2.2945,
		"height": 330.0,
		"tags": ["landmark"],
		"createdAt": "2026-03-14T09:26:53.589Z",
		"updatedAt": "2026-03-15T10:00:00.000Z",
	})
}

#[test]
fn a_place_created_without_description_has_no_description_member() {
	let place = PlaceCreate {
		name: "Eiffel Tower".to_owned(),
		description: None,
		latitude: 48.8584,
		longitude: 2.2945,
		height: 0.0,
		tags: Vec::new(),
	};
	assert_eq!(
		serde_json::to_value(place).unwrap(),
		json!({
			"name": "Eiffel Tower",
			"latitude": 48.8584,
			"longitude": 2.2945,
			"height": 0.0,
			"tags": [],
		})
	);
}

#[test]
fn a_patch_carries_only_the_members_set() {
	let patch = PlacePatch {
		name: Some("Tour Eiffel".to_owned()),
		..PlacePatch::default()
	};
	assert_eq!(
		serde_json::to_value(patch).unwrap(),
		json!({ "name": "Tour Eiffel" })
	);
}

#[test]
fn a_patch_with_a_null_description_sends_null() {
	let patch = PlacePatch {
		description: Some(None),
		..PlacePatch::default()
	};
	assert_eq!(
		serde_json::to_value(patch).unwrap(),
		json!({ "description": null })
	);
}

#[test]
fn a_patch_with_a_description_sets_it() {
	let patch = PlacePatch {
		description: Some(Some("Wrought-iron tower".to_owned())),
		tags: Some(vec!["landmark".to_owned()]),
		..PlacePatch::default()
	};
	assert_eq!(
		serde_json::to_value(patch).unwrap(),
		json!({ "description": "Wrought-iron tower", "tags": ["landmark"] })
	);
}

#[test]
fn a_place_reads_camel_case_and_ignores_members_it_does_not_know() {
	let mut value = place_json();
	value["rating"] = json!(5);
	let place: Place = serde_json::from_value(value).unwrap();
	assert_eq!(place.description, None);
	assert_eq!(place.created_at, "2026-03-14T09:26:53.589Z");
	assert_eq!(place.updated_at, "2026-03-15T10:00:00.000Z");
	assert_eq!(place.tags, ["landmark"]);
	assert_eq!(serde_json::to_value(place).unwrap(), place_json());
}

#[test]
fn a_page_carries_a_cursor_only_while_more_follow() {
	let page: PlaceList =
		serde_json::from_value(json!({ "items": [place_json()], "nextCursor": "MDE5N2YzYTI" }))
			.unwrap();
	assert_eq!(page.items.len(), 1);
	assert_eq!(page.next_cursor.as_deref(), Some("MDE5N2YzYTI"));
	let last: PlaceList = serde_json::from_value(json!({ "items": [] })).unwrap();
	assert_eq!(last.next_cursor, None);
}

#[test]
fn a_nearby_search_uses_the_service_parameter_names() {
	let query = NearbyQuery {
		latitude: 48.8584,
		longitude: 2.2945,
		radius: 1000.0,
		limit: 10,
	};
	assert_eq!(
		serde_json::to_value(query).unwrap(),
		json!({ "latitude": 48.8584, "longitude": 2.2945, "radius": 1000.0, "limit": 10 })
	);
	let found: NearbyPlaceList =
		serde_json::from_value(json!({ "items": [{ "place": place_json(), "distance": 12.5 }] }))
			.unwrap();
	assert_eq!(found.items[0].place.name, "Eiffel Tower");
	assert_eq!(found.items[0].distance.to_bits(), 12.5_f64.to_bits());
}

#[test]
fn a_place_schema_names_the_members_a_place_writes() {
	let schema = crate::output_schema::<Place>();
	assert_eq!(
		schema["required"],
		json!([
			"id",
			"name",
			"latitude",
			"longitude",
			"height",
			"tags",
			"createdAt",
			"updatedAt",
		])
	);
	assert!(schema["properties"]["description"].is_object(), "{schema}");
}

#[test]
fn a_page_schema_makes_the_cursor_optional() {
	let schema = crate::output_schema::<PlaceList>();
	assert_eq!(schema["required"], json!(["items"]));
	assert!(schema["properties"]["nextCursor"].is_object(), "{schema}");
}
