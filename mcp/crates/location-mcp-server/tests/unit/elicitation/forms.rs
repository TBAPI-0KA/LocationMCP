use location_client::places::Place;
use location_mcp_server::elicitation::{Flow, forms};
use serde_json::json;

fn eiffel_tower() -> Place {
	Place {
		id: "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90".to_owned(),
		name: "Eiffel Tower".to_owned(),
		description: Some("Wrought-iron lattice tower".to_owned()),
		latitude: 48.8584,
		longitude: 2.2945,
		height: 0.0,
		tags: Vec::new(),
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:53.589Z".to_owned(),
	}
}

#[test]
fn the_origin_form_requires_latitude_and_longitude_and_defaults_the_height_to_zero() {
	let question = forms::origin();
	assert_eq!(question.flow, Flow::Origin);
	assert!(question.message.contains("origin"), "{}", question.message);
	let schema = serde_json::to_value(&question.schema).expect("a schema");
	assert_eq!(schema["type"], "object");
	assert_eq!(schema["required"], json!(["latitude", "longitude"]));
	let properties = &schema["properties"];
	for (name, bound) in [("latitude", 90.0), ("longitude", 180.0)] {
		assert_eq!(properties[name]["type"], "number", "{name}");
		assert_eq!(properties[name]["minimum"], -bound, "{name}");
		assert_eq!(properties[name]["maximum"], bound, "{name}");
	}
	assert_eq!(properties["height"]["type"], "number");
	assert_eq!(properties["height"]["default"], 0.0);
}

#[test]
fn the_deletion_form_names_the_place_and_its_coordinates_and_confirms_nothing_by_default() {
	let question = forms::deletion(&eiffel_tower());
	assert_eq!(question.flow, Flow::Deletion);
	assert!(
		question.message.contains("`Eiffel Tower`"),
		"{}",
		question.message
	);
	assert!(
		question
			.message
			.contains("48.8584 degrees north, 2.2945 degrees east, 0 m height"),
		"{}",
		question.message
	);
	let schema = serde_json::to_value(&question.schema).expect("a schema");
	assert_eq!(
		schema["properties"],
		json!({
			"confirm": {
				"type": "boolean",
				"title": "Delete the place",
				"description": "The deletion cannot be undone.",
				"default": false,
			}
		})
	);
}
