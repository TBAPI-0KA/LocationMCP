// `level` is built on rmcp's deprecated logging API, and so are its tests.
#![allow(deprecated)]

use location_demo::commands::{Command, parse_line, parse_words};
use rmcp::model::{JsonObject, LoggingLevel, Reference};
use serde_json::{Value, json};

fn parsed(line: &str) -> Command {
	parse_line(line)
		.unwrap_or_else(|error| panic!("{line}: {error}"))
		.unwrap_or_else(|| panic!("{line}: no command"))
}

fn refused(line: &str) -> String {
	parse_line(line)
		.expect_err(&format!("{line} is refused"))
		.to_string()
}

fn object(value: Value) -> JsonObject {
	let Value::Object(object) = value else {
		panic!("an object: {value}");
	};
	object
}

#[test]
fn a_blank_line_is_no_command() {
	assert_eq!(parse_line("   "), Ok(None));
	assert_eq!(parse_line(""), Ok(None));
}

#[test]
fn parses_the_commands_without_arguments() {
	for (line, command) in [
		("help", Command::Help),
		("info", Command::Info),
		("tools", Command::Tools),
		("resources", Command::Resources),
		("templates", Command::Templates),
		("prompts", Command::Prompts),
		("quit", Command::Quit),
		("  tools  ", Command::Tools),
	] {
		assert_eq!(parsed(line), command, "{line}");
	}
}

#[test]
fn a_command_without_arguments_refuses_one() {
	let message = refused("tools all");
	assert!(message.contains("`tools` takes no arguments"), "{message}");
}

#[test]
fn call_takes_the_json_to_the_end_of_the_line() {
	let line = r#"call measure_distance {"from": {"latitude": 48.8584, "longitude": 2.2945}, "to": {"latitude": 51.5007, "longitude": -0.1246}}"#;
	assert_eq!(
		parsed(line),
		Command::Call {
			tool: "measure_distance".to_owned(),
			arguments: object(json!({
				"from": { "latitude": 48.8584, "longitude": 2.2945 },
				"to": { "latitude": 51.5007, "longitude": -0.1246 },
			})),
		}
	);
}

#[test]
fn call_keeps_the_spaces_inside_the_json() {
	let Command::Call { arguments, .. } = parsed(r#"call create_place {"name": "Big  Ben"}"#)
	else {
		panic!("a call");
	};
	assert_eq!(arguments["name"], "Big  Ben");
}

#[test]
fn call_without_arguments_sends_an_empty_object() {
	assert_eq!(
		parsed("call list_places"),
		Command::Call {
			tool: "list_places".to_owned(),
			arguments: JsonObject::new(),
		}
	);
}

#[test]
fn call_refuses_invalid_json() {
	let message = refused(r#"call measure_distance {"from":"#);
	assert!(message.contains("not valid JSON"), "{message}");
}

#[test]
fn call_refuses_json_that_is_not_an_object() {
	let message = refused("call measure_distance [1, 2]");
	assert!(message.contains("must be a JSON object"), "{message}");
}

#[test]
fn call_needs_a_tool() {
	let message = refused("call");
	assert!(message.contains("call <tool>"), "{message}");
}

#[test]
fn read_takes_one_uri() {
	assert_eq!(
		parsed("read ui://location-mcp/map"),
		Command::Read {
			uri: "ui://location-mcp/map".to_owned()
		}
	);
	assert!(refused("read").contains("read <uri>"));
	assert!(refused("read a b").contains("read <uri>"));
}

#[test]
fn prompt_takes_argument_value_pairs() {
	assert_eq!(
		parsed("prompt explore-place place=0197f3a2 radius=5000"),
		Command::Prompt {
			name: "explore-place".to_owned(),
			arguments: object(json!({ "place": "0197f3a2", "radius": "5000" })),
		}
	);
	assert_eq!(
		parsed("prompt convert-file"),
		Command::Prompt {
			name: "convert-file".to_owned(),
			arguments: JsonObject::new(),
		}
	);
}

#[test]
fn prompt_refuses_a_word_that_is_no_pair() {
	let message = refused("prompt explore-place 0197f3a2");
	assert!(
		message.contains("`0197f3a2` is no <argument>=<value> pair"),
		"{message}"
	);
	assert!(refused("prompt explore-place =5").contains("no <argument>=<value> pair"));
	assert!(refused("prompt").contains("prompt <name>"));
}

#[test]
fn complete_takes_a_prompt_or_a_template() {
	assert_eq!(
		parsed("complete convert-file to e"),
		Command::Complete {
			reference: Reference::for_prompt("convert-file"),
			argument: "to".to_owned(),
			prefix: "e".to_owned(),
		}
	);
	assert_eq!(
		parsed("complete location://places/{id} id"),
		Command::Complete {
			reference: Reference::for_resource("location://places/{id}"),
			argument: "id".to_owned(),
			prefix: String::new(),
		}
	);
}

#[test]
fn complete_needs_a_reference_and_an_argument() {
	for line in ["complete", "complete convert-file", "complete a b c d"] {
		assert!(
			refused(line).contains("complete <prompt or template>"),
			"{line}"
		);
	}
}

#[test]
fn level_takes_a_level() {
	assert_eq!(parsed("level info"), Command::Level(LoggingLevel::Info));
	assert_eq!(
		parsed("level emergency"),
		Command::Level(LoggingLevel::Emergency)
	);
	assert!(refused("level loud").contains("`loud` is no level"));
	assert!(refused("level").contains("level <level>"));
}

#[test]
fn subscribe_and_unsubscribe_take_one_uri() {
	assert_eq!(
		parsed("subscribe location://places/p1"),
		Command::Subscribe {
			uri: "location://places/p1".to_owned()
		}
	);
	assert_eq!(
		parsed("unsubscribe location://places/p1"),
		Command::Unsubscribe {
			uri: "location://places/p1".to_owned()
		}
	);
	assert!(refused("subscribe").contains("subscribe <uri>"));
	assert!(refused("unsubscribe a b").contains("unsubscribe <uri>"));
}

#[test]
fn an_unknown_command_points_to_help() {
	let message = refused("convert samples/capitals.csv");
	assert!(message.contains("Unknown command `convert`"), "{message}");
	assert!(message.contains("help"), "{message}");
}

#[test]
fn words_are_joined_into_the_line_a_session_reads() {
	let words: Vec<String> = [
		"call",
		"measure_area",
		r#"{"vertices": [{"latitude": 0, "longitude": 0},"#,
		r#"{"latitude": 0, "longitude": 1}]}"#,
	]
	.map(str::to_owned)
	.into();
	let Command::Call { tool, arguments } = parse_words(&words).expect("a command") else {
		panic!("a call");
	};
	assert_eq!(tool, "measure_area");
	assert_eq!(arguments["vertices"].as_array().map(Vec::len), Some(2));
}

#[test]
fn words_without_a_command_are_refused() {
	assert!(parse_words(&[" ".to_owned()]).is_err());
}
