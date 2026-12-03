//! The life of a place, from its creation to its confirmed deletion.

use serde_json::{Value, json};

use crate::support::{Host, accept, assert_near, form};

targets!(scenario: stdio_2026_07_28, stdio_2025_11_25, http_2026_07_28, http_2025_11_25);

async fn scenario(host: &Host) {
	let place = host.create_place("places", 48.8584, 2.2945).await;
	let listed = listed(host, &place.id).await;
	assert_eq!(listed["name"], place.name);

	let nearby = host
		.call(
			"find_nearby_places",
			&json!({ "latitude": 48.8584, "longitude": 2.2945, "radius": 10, "limit": 100 }),
		)
		.await
		.succeeded()
		.json();
	let found = nearby["items"]
		.as_array()
		.expect("the places found")
		.iter()
		.find(|item| item["place"]["id"] == place.id.as_str())
		.unwrap_or_else(|| panic!("{} is not near its own coordinates: {nearby}", place.id));
	assert_near(&found["distance"], 0.0, 1e-2);

	let description = format!("{} updated", place.name);
	let updated = host
		.call(
			"update_place",
			&json!({ "id": place.id, "description": description, "tags": ["e2e"] }),
		)
		.await
		.succeeded()
		.json();
	assert_eq!(updated["description"], description.as_str());
	assert_eq!(updated["tags"], json!(["e2e"]));

	host.user.answer(accept(json!({ "confirm": true })));
	let deleted = host
		.call("delete_place", &json!({ "id": place.id }))
		.await
		.succeeded()
		.json();
	assert_eq!(deleted["deleted"], true);
	assert_eq!(deleted["place"]["id"], place.id.as_str());
	let questions = host.user.questions();
	let [question] = questions.as_slice() else {
		panic!("one question, not {questions:?}");
	};
	let (message, fields) = form(question);
	assert!(message.contains(&place.name), "{message}");
	assert_eq!(fields, ["confirm"]);

	let code = if host.target.legacy() { -32002 } else { -32602 };
	let unknown = host.run(&format!("read {}", place.uri())).await.failed();
	assert!(
		unknown.contains(&format!("error {code}: ")) && unknown.contains(&place.id),
		"{}",
		unknown.text()
	);
}

/// The place with `id` as `list_places` gives it, from the page where it appears.
async fn listed(host: &Host, id: &str) -> Value {
	let mut arguments = json!({ "limit": 100 });
	loop {
		let page = host
			.call("list_places", &arguments)
			.await
			.succeeded()
			.json();
		let items = page["items"].as_array().expect("the places of the page");
		if let Some(place) = items.iter().find(|place| place["id"] == id) {
			return place.clone();
		}
		let cursor = page["nextCursor"]
			.as_str()
			.unwrap_or_else(|| panic!("{id} is on no page"));
		arguments["cursor"] = json!(cursor);
	}
}
