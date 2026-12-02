use std::{
	thread,
	time::{Duration, Instant},
};

use location_mcp_server::elicitation::{
	Flow,
	state::{Rejected, RequestStates, STATE_TTL, digest},
};
use rmcp::model::{JsonObject, RequestStateCodec};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{codec, object, states};

const TOOL: &str = "convert_coordinates";

fn arguments() -> JsonObject {
	object(json!({ "from": "llh", "to": "enu", "point": { "latitude": 1, "longitude": 2 } }))
}

/// `state` with one character changed.
fn altered(state: &str) -> String {
	let mut characters: Vec<char> = state.chars().collect();
	let middle = characters.len() / 2;
	characters[middle] = if characters[middle] == 'A' { 'B' } else { 'A' };
	characters.into_iter().collect()
}

#[test]
fn states_open_for_ten_minutes_in_the_server() {
	assert_eq!(STATE_TTL, Duration::from_secs(600));
}

#[test]
fn a_state_opens_for_its_question_tool_and_arguments() {
	let states = states();
	for flow in [Flow::Origin, Flow::Deletion] {
		let state = states.seal(flow, TOOL, &arguments());
		assert_eq!(states.open(&state, flow, TOOL, &arguments()), Ok(()));
	}
}

#[test]
fn a_state_with_one_character_changed_does_not_open() {
	let states = states();
	let state = states.seal(Flow::Origin, TOOL, &arguments());
	let altered = altered(&state);
	assert_ne!(altered, state);
	assert_eq!(
		states.open(&altered, Flow::Origin, TOOL, &arguments()),
		Err(Rejected::Invalid)
	);
	assert_eq!(
		states.open("not a state", Flow::Origin, TOOL, &arguments()),
		Err(Rejected::Invalid)
	);
}

#[test]
fn a_state_does_not_open_for_other_arguments_or_another_tool() {
	let states = states();
	let state = states.seal(Flow::Origin, TOOL, &arguments());
	let mut other = arguments();
	other.insert("to".to_owned(), json!("ecef"));
	assert_eq!(
		states.open(&state, Flow::Origin, TOOL, &other),
		Err(Rejected::Invalid)
	);
	assert_eq!(
		states.open(&state, Flow::Origin, "convert_points", &arguments()),
		Err(Rejected::Invalid)
	);
}

#[test]
fn a_state_does_not_open_for_the_other_question() {
	let states = states();
	let state = states.seal(Flow::Deletion, TOOL, &arguments());
	assert_eq!(
		states.open(&state, Flow::Origin, TOOL, &arguments()),
		Err(Rejected::OtherFlow)
	);
}

#[test]
fn a_state_sealed_with_another_key_does_not_open() {
	let other = RequestStates::new(
		RequestStateCodec::try_new([8; 32]).expect("a key of 32 bytes"),
		STATE_TTL,
	);
	let state = other.seal(Flow::Origin, TOOL, &arguments());
	assert_eq!(
		states().open(&state, Flow::Origin, TOOL, &arguments()),
		Err(Rejected::Invalid)
	);
}

#[test]
fn a_state_no_longer_opens_once_its_time_has_passed() {
	let states = RequestStates::new(codec(), Duration::ZERO);
	let state = states.seal(Flow::Origin, TOOL, &arguments());
	// The expiry is a millisecond of the wall clock: the state opens until that millisecond ends.
	let deadline = Instant::now() + Duration::from_secs(5);
	loop {
		match states.open(&state, Flow::Origin, TOOL, &arguments()) {
			Err(Rejected::Expired) => break,
			Ok(()) if Instant::now() < deadline => thread::sleep(Duration::from_millis(1)),
			other => panic!("the state did not expire: {other:?}"),
		}
	}
}

#[test]
fn the_digest_is_sha_256_of_the_arguments_with_sorted_members_and_no_spaces() {
	let arguments = object(json!({
		"to": "enu",
		"point": { "longitude": 2.5, "latitude": -1 },
		"tags": ["a \"quoted\" tag", null, true],
	}));
	let canonical = r#"{"point":{"latitude":-1,"longitude":2.5},"tags":["a \"quoted\" tag",null,true],"to":"enu"}"#;
	let expected: [u8; 32] = Sha256::digest(canonical.as_bytes()).into();
	assert_eq!(digest(&arguments), expected);
}

#[test]
fn the_digest_does_not_depend_on_the_order_the_members_arrive_in() {
	let mut forward = JsonObject::new();
	forward.insert("from".to_owned(), json!("llh"));
	forward.insert("point".to_owned(), json!({ "latitude": 1, "longitude": 2 }));
	let mut backward = JsonObject::new();
	let mut point = JsonObject::new();
	point.insert("longitude".to_owned(), json!(2));
	point.insert("latitude".to_owned(), json!(1));
	backward.insert("point".to_owned(), Value::Object(point));
	backward.insert("from".to_owned(), json!("llh"));
	assert_eq!(digest(&forward), digest(&backward));
	forward.insert("from".to_owned(), json!("enu"));
	assert_ne!(digest(&forward), digest(&backward));
}
