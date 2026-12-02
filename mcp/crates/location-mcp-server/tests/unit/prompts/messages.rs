use location_client::{coordinates::Frame, places::Place};
use location_mcp_server::prompts::messages::{compare_places, convert_file, explore_place};
use rmcp::model::{PromptMessage, ResourceContents, Role};
use serde_json::Value;

fn place(id: &str, name: &str) -> Place {
	Place {
		id: id.to_owned(),
		name: name.to_owned(),
		description: None,
		latitude: 48.8606,
		longitude: 2.3376,
		height: 35.0,
		tags: Vec::new(),
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-15T10:00:00.000Z".to_owned(),
	}
}

fn text(message: &PromptMessage) -> &str {
	&message.content.as_text().expect("a text message").text
}

/// The URI and parsed JSON of an embedded resource message.
fn embedded(message: &PromptMessage) -> (&str, Value) {
	let resource = message.content.as_resource().expect("an embedded resource");
	let ResourceContents::TextResourceContents {
		uri,
		mime_type,
		text,
		..
	} = &resource.resource
	else {
		panic!("a text resource");
	};
	assert_eq!(mime_type.as_deref(), Some("application/json"));
	(uri, serde_json::from_str(text).expect("the text is JSON"))
}

#[test]
fn convert_file_is_one_user_message_naming_the_tool_the_path_and_the_frame() {
	let messages = convert_file("samples/capitals.csv", Frame::Ecef);
	let [message] = messages.as_slice() else {
		panic!("one message, got {messages:?}");
	};
	assert_eq!(message.role, Role::User);
	let text = text(message);
	for expected in [
		"`convert_file`",
		"`samples/capitals.csv`",
		"`ecef`",
		"number of points",
		"extent",
	] {
		assert!(text.contains(expected), "{expected}: {text}");
	}
}

#[test]
fn explore_place_embeds_the_place_and_names_the_radius_and_the_tools() {
	let louvre = place("0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90", "Louvre");
	let messages = explore_place(&louvre, 5000.0);
	let [resource, request] = messages.as_slice() else {
		panic!("two messages, got {messages:?}");
	};
	let (uri, json) = embedded(resource);
	assert_eq!(
		uri,
		"location://places/0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90"
	);
	assert_eq!(json, serde_json::to_value(&louvre).unwrap());
	assert_eq!((&resource.role, &request.role), (&Role::User, &Role::User));
	let text = text(request);
	for expected in [
		uri,
		"`Louvre`",
		"5000 meters",
		"`find_nearby_places`",
		"`measure_distance`",
		"bearing",
	] {
		assert!(text.contains(expected), "{expected}: {text}");
	}
}

#[test]
fn a_fractional_radius_is_written_as_given() {
	let messages = explore_place(&place("a", "Louvre"), 2500.5);
	assert!(text(&messages[1]).contains("2500.5 meters"));
}

#[test]
fn compare_places_embeds_both_places_and_names_the_three_methods() {
	let louvre = place("0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90", "Louvre");
	let big_ben = place("0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91", "Big Ben");
	let messages = compare_places(&louvre, &big_ben);
	let [first, second, request] = messages.as_slice() else {
		panic!("three messages, got {messages:?}");
	};
	assert_eq!(embedded(first).1, serde_json::to_value(&louvre).unwrap());
	assert_eq!(embedded(second).1, serde_json::to_value(&big_ben).unwrap());
	let text = text(request);
	for expected in [
		"location://places/0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90",
		"location://places/0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91",
		"`measure_distance`",
		"`geodesic`",
		"`haversine`",
		"`chord`",
		"differ",
	] {
		assert!(text.contains(expected), "{expected}: {text}");
	}
}
