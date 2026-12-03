// Sampling replies are built on rmcp's deprecated sampling API, and so are their tests.
#![allow(deprecated)]

use std::{
	collections::VecDeque,
	sync::{Arc, Mutex},
};

use location_demo::{
	questions::{Field, TerminalUser, User, field_value, fields, question, sampling_request},
	terminal::Input,
};
use rmcp::model::{
	CreateMessageRequestParams, ElicitRequestParams, ElicitResult, ElicitationAction,
	ElicitationSchema, EnumSchema, PrimitiveSchemaDefinition, SamplingMessage,
};
use serde_json::{Value, json};

use crate::{output, scripted_inputs, scripted_terminal};

/// The form of the ENU origin, as the server sends it.
fn origin_schema() -> ElicitationSchema {
	ElicitationSchema::builder()
		.required_number_property("latitude", |latitude| {
			latitude
				.range(-90.0, 90.0)
				.title("Latitude")
				.description("Geodetic latitude in degrees, from -90 to 90.")
		})
		.required_number_property("longitude", |longitude| {
			longitude.range(-180.0, 180.0).title("Longitude")
		})
		.number_property("height", |height| height.with_default(0.0).title("Height"))
		.build_unchecked()
}

fn field<'a>(schema: &'a ElicitationSchema, name: &str) -> Field<'a> {
	fields(schema)
		.into_iter()
		.find(|field| field.name == name)
		.unwrap_or_else(|| panic!("a field `{name}`"))
}

fn form_schema(json: Value) -> ElicitationSchema {
	serde_json::from_value(json).expect("a schema")
}

#[test]
fn required_fields_come_first_in_the_order_of_required() {
	let schema: ElicitationSchema = serde_json::from_str(
		r#"{"type":"object","properties":{"height":{"type":"number"},"latitude":{"type":"number"},"longitude":{"type":"number"}},"required":["latitude","longitude"]}"#,
	)
	.expect("a schema");
	let fields = fields(&schema);
	let names: Vec<&str> = fields.iter().map(|field| field.name).collect();
	assert_eq!(names, ["latitude", "longitude", "height"]);
	assert!(fields[0].required);
	assert!(fields[1].required);
	assert!(!fields[2].required);
}

#[test]
fn optional_fields_keep_the_order_of_the_wire() {
	let schema: ElicitationSchema = serde_json::from_str(
		r#"{"type":"object","properties":{"zeta":{"type":"string"},"alpha":{"type":"string"}}}"#,
	)
	.expect("a schema");
	let names: Vec<&str> = fields(&schema).iter().map(|field| field.name).collect();
	assert_eq!(names, ["zeta", "alpha"]);
}

#[test]
fn the_question_shows_title_description_type_bounds_default_and_requirement() {
	let schema = origin_schema();
	assert_eq!(
		question(&field(&schema, "latitude")),
		"Latitude: Geodetic latitude in degrees, from -90 to 90. [number, from -90 to 90, required]"
	);
	assert_eq!(
		question(&field(&schema, "height")),
		"Height [number, default 0]"
	);
	let allowed = form_schema(json!({
		"type": "object",
		"properties": { "to": { "type": "string", "enum": ["llh", "ecef", "enu"] } }
	}));
	assert_eq!(
		question(&field(&allowed, "to")),
		"to [one value, one of llh, ecef, enu]"
	);
}

#[test]
fn a_number_is_read_within_its_bounds() {
	let schema = origin_schema();
	let latitude = field(&schema, "latitude");
	assert_eq!(
		field_value(&latitude, " 48.8584 "),
		Ok(Some(json!(48.8584)))
	);
	assert_eq!(
		field_value(&latitude, "91"),
		Err("91 exceeds the maximum, 90.".to_owned())
	);
	assert_eq!(
		field_value(&latitude, "-90.5"),
		Err("-90.5 is below the minimum, -90.".to_owned())
	);
	assert_eq!(
		field_value(&latitude, "north"),
		Err("north is not a number.".to_owned())
	);
}

#[test]
fn an_empty_answer_takes_the_default_omits_an_optional_field_or_asks_again() {
	let schema = origin_schema();
	assert_eq!(
		field_value(&field(&schema, "height"), ""),
		Ok(Some(json!(0.0)))
	);
	assert_eq!(
		field_value(&field(&schema, "latitude"), ""),
		Err("latitude is required.".to_owned())
	);
	let optional = form_schema(json!({
		"type": "object",
		"properties": { "note": { "type": "string" } }
	}));
	assert_eq!(field_value(&field(&optional, "note"), "  "), Ok(None));
}

#[test]
fn a_boolean_takes_yes_and_no_in_their_spellings() {
	let schema = form_schema(json!({
		"type": "object",
		"properties": { "confirm": { "type": "boolean", "default": false } }
	}));
	let confirm = field(&schema, "confirm");
	for yes in ["y", "yes", "true", "YES"] {
		assert_eq!(field_value(&confirm, yes), Ok(Some(json!(true))), "{yes}");
	}
	for no in ["n", "no", "false"] {
		assert_eq!(field_value(&confirm, no), Ok(Some(json!(false))), "{no}");
	}
	assert_eq!(field_value(&confirm, ""), Ok(Some(json!(false))));
	assert!(field_value(&confirm, "maybe").is_err());
}

#[test]
fn an_integer_is_read_within_its_bounds() {
	let schema = form_schema(json!({
		"type": "object",
		"properties": { "count": { "type": "integer", "minimum": 1, "maximum": 10 } }
	}));
	let count = field(&schema, "count");
	assert_eq!(field_value(&count, "3"), Ok(Some(json!(3))));
	assert_eq!(
		field_value(&count, "2.5"),
		Err("2.5 is not an integer.".to_owned())
	);
	assert_eq!(
		field_value(&count, "11"),
		Err("11 exceeds the maximum, 10.".to_owned())
	);
}

#[test]
fn a_string_is_read_within_its_lengths() {
	let schema = form_schema(json!({
		"type": "object",
		"properties": { "name": { "type": "string", "minLength": 2, "maxLength": 4 } }
	}));
	let name = field(&schema, "name");
	assert_eq!(field_value(&name, "Ben"), Ok(Some(json!("Ben"))));
	assert!(
		field_value(&name, "B")
			.unwrap_err()
			.contains("shorter than 2")
	);
	assert!(
		field_value(&name, "Big Ben")
			.unwrap_err()
			.contains("longer than 4")
	);
}

#[test]
fn an_enum_takes_one_of_its_values() {
	let schema = form_schema(json!({
		"type": "object",
		"properties": { "to": { "type": "string", "enum": ["llh", "ecef", "enu"] } }
	}));
	assert!(matches!(
		schema.properties["to"],
		PrimitiveSchemaDefinition::Enum(EnumSchema::Single(_))
	));
	let to = field(&schema, "to");
	assert_eq!(field_value(&to, "enu"), Ok(Some(json!("enu"))));
	assert_eq!(
		field_value(&to, "utm"),
		Err("utm is not one of llh, ecef, enu.".to_owned())
	);
}

#[test]
fn a_multiple_choice_takes_values_separated_by_commas() {
	let schema = form_schema(json!({
		"type": "object",
		"properties": {
			"tags": {
				"type": "array",
				"items": { "type": "string", "enum": ["landmark", "capital", "summit"] },
				"maxItems": 2
			}
		}
	}));
	let tags = field(&schema, "tags");
	assert_eq!(
		field_value(&tags, "landmark, summit"),
		Ok(Some(json!(["landmark", "summit"])))
	);
	assert!(
		field_value(&tags, "landmark, beach")
			.unwrap_err()
			.contains("beach")
	);
	assert_eq!(
		field_value(&tags, "landmark,capital,summit"),
		Err("Choose at most 2.".to_owned())
	);
}

fn form() -> ElicitRequestParams {
	ElicitRequestParams::FormElicitationParams {
		meta: None,
		message: "Enter the origin.".to_owned(),
		requested_schema: origin_schema(),
	}
}

async fn elicit(lines: &[&str]) -> (ElicitResult, String) {
	let (terminal, printed) = scripted_terminal(lines);
	let user = TerminalUser::new(Arc::new(terminal));
	let result = user.elicit(&form()).await;
	(result, output(&printed))
}

#[tokio::test]
async fn an_accepted_form_is_answered_field_by_field_and_asked_again_when_out_of_bounds() {
	// Accept, then latitude out of bounds and again, longitude, and the default height.
	let (result, printed) = elicit(&["", "91", "48.8584", "2.2945", ""]).await;
	assert_eq!(
		result,
		ElicitResult::new(ElicitationAction::Accept).with_content(json!({
			"height": 0.0,
			"latitude": 48.8584,
			"longitude": 2.2945,
		}))
	);
	assert!(printed.starts_with("Enter the origin.\nAccept, decline or cancel? [accept]"));
	assert!(printed.contains("91 exceeds the maximum, 90."), "{printed}");
}

#[tokio::test]
async fn a_form_can_be_declined_or_cancelled() {
	assert_eq!(
		elicit(&["decline"]).await.0,
		ElicitResult::new(ElicitationAction::Decline)
	);
	assert_eq!(
		elicit(&["c"]).await.0,
		ElicitResult::new(ElicitationAction::Cancel)
	);
	let (result, printed) = elicit(&["maybe", "d"]).await;
	assert_eq!(result, ElicitResult::new(ElicitationAction::Decline));
	assert!(
		printed.contains("Answer accept, decline or cancel."),
		"{printed}"
	);
}

#[tokio::test]
async fn the_end_of_the_input_or_ctrl_c_cancels_a_question() {
	assert_eq!(
		elicit(&[]).await.0,
		ElicitResult::new(ElicitationAction::Cancel)
	);
	assert_eq!(
		elicit(&["accept", "0"]).await.0,
		ElicitResult::new(ElicitationAction::Cancel)
	);
	let inputs = Arc::new(Mutex::new(VecDeque::from([
		Input::Line("accept".to_owned()),
		Input::Interrupted,
	])));
	let (terminal, _) = scripted_inputs(inputs);
	let result = TerminalUser::new(Arc::new(terminal)).elicit(&form()).await;
	assert_eq!(result, ElicitResult::new(ElicitationAction::Cancel));
}

#[tokio::test]
async fn a_url_request_is_declined_without_a_question() {
	let (terminal, printed) = scripted_terminal(&[]);
	let request = ElicitRequestParams::UrlElicitationParams {
		meta: None,
		message: "Sign in.".to_owned(),
		url: "https://example.com".to_owned(),
		elicitation_id: String::new(),
	};
	let result = TerminalUser::new(Arc::new(terminal)).elicit(&request).await;
	assert_eq!(result, ElicitResult::new(ElicitationAction::Decline));
	assert_eq!(output(&printed), "");
}

fn sampling() -> CreateMessageRequestParams {
	CreateMessageRequestParams::new(
		vec![SamplingMessage::user_text(r#"{"name":"Big Ben"}"#)],
		200,
	)
	.with_system_prompt("You write gazetteer entries.")
}

#[test]
fn a_sampling_request_shows_the_system_prompt_the_messages_and_the_limit() {
	assert_eq!(
		sampling_request(&sampling()),
		"The server asks for a model's reply of at most 200 tokens.\n\
		 system: You write gazetteer entries.\n\
		 user: {\"name\":\"Big Ben\"}\n\
		 Type the reply; an empty line declines."
	);
}

#[tokio::test]
async fn a_typed_reply_answers_a_sampling_request_and_an_empty_one_declines_it() {
	let (terminal, _) = scripted_terminal(&["  A clock tower in London.  "]);
	let user = TerminalUser::new(Arc::new(terminal));
	assert_eq!(
		user.sample(&sampling()).await.as_deref(),
		Some("A clock tower in London.")
	);
	let (terminal, _) = scripted_terminal(&[""]);
	assert_eq!(
		TerminalUser::new(Arc::new(terminal))
			.sample(&sampling())
			.await,
		None
	);
	let (terminal, _) = scripted_terminal(&[]);
	assert_eq!(
		TerminalUser::new(Arc::new(terminal))
			.sample(&sampling())
			.await,
		None
	);
}
