// Log messages are built on rmcp's deprecated logging API, and so are their tests.
#![allow(deprecated)]

use location_demo::{connection::Transport, render};
use rmcp::{
	ServiceError,
	model::{
		CallToolResult, CompletionInfo, ContentBlock, ErrorData, ExtensionCapabilities,
		GetPromptResult, Implementation, LoggingLevel, LoggingMessageNotificationParam,
		NumberOrString, ProgressNotificationParam, ProgressToken, Prompt, PromptArgument,
		ProtocolVersion, ReadResourceResult, Resource, ResourceContents, ResourceTemplate,
		ServerCapabilities, ServerPeerInfo, Task, TaskStatus, Tool, ToolAnnotations,
	},
};
use serde_json::{Value, json};

#[test]
fn a_text_block_is_printed_as_it_is() {
	let result = CallToolResult::structured(json!({ "distance": 341_562.4 }));
	assert_eq!(render::tool_result(&result), r#"{"distance":341562.4}"#);
}

#[test]
fn an_error_result_begins_with_error() {
	let result = CallToolResult::error(vec![ContentBlock::text("origin: required.")]);
	assert_eq!(render::tool_result(&result), "Error: origin: required.");
}

#[test]
fn blocks_are_printed_in_order_links_with_their_uri_and_name() {
	let result = CallToolResult::success(vec![
		ContentBlock::text("Converted 40 points."),
		ContentBlock::resource_link(Resource::new(
			"location://jobs/j1/result",
			"Result of job j1",
		)),
		ContentBlock::resource_link(Resource::new("location://jobs/j1", "Job j1")),
	]);
	assert_eq!(
		render::tool_result(&result),
		"Converted 40 points.\n\
		 link: location://jobs/j1/result (Result of job j1)\n\
		 link: location://jobs/j1 (Job j1)"
	);
}

#[test]
fn an_embedded_resource_shows_its_uri_and_text() {
	let result = CallToolResult::success(vec![ContentBlock::embedded_text(
		"location://places/p1",
		r#"{"name":"Big Ben"}"#,
	)]);
	assert_eq!(
		render::tool_result(&result),
		"resource: location://places/p1\n{\"name\":\"Big Ben\"}"
	);
}

#[test]
fn media_show_their_type_and_size() {
	let result = CallToolResult::success(vec![
		ContentBlock::image("AAAA", "image/png"),
		ContentBlock::resource(
			ResourceContents::blob("AAA=", "location://blobs/b1").with_mime_type("application/zip"),
		),
	]);
	assert_eq!(
		render::tool_result(&result),
		"image: image/png, 3 bytes\nresource: location://blobs/b1 (application/zip, 2 bytes)"
	);
}

#[test]
fn json_contents_are_pretty_printed() {
	let result = ReadResourceResult::new(vec![
		ResourceContents::text(r#"{"name":"Big Ben","tags":[]}"#, "location://places/p1")
			.with_mime_type("application/json"),
	]);
	assert_eq!(
		render::resource_contents(&result),
		"{\n  \"name\": \"Big Ben\",\n  \"tags\": []\n}"
	);
}

#[test]
fn other_text_is_printed_as_it_is() {
	let result = ReadResourceResult::new(vec![ResourceContents::text("plain words", "note://n1")]);
	assert_eq!(render::resource_contents(&result), "plain words");
}

#[test]
fn an_html_document_or_a_blob_shows_its_type_and_size() {
	let html = ResourceContents::text("<!doctype html><p>map</p>", "ui://location-mcp/map")
		.with_mime_type("text/html;profile=mcp-app");
	let blob = ResourceContents::blob("AAAAAA==", "data://b1");
	let result = ReadResourceResult::new(vec![html, blob]);
	assert_eq!(
		render::resource_contents(&result),
		"text/html;profile=mcp-app, 25 bytes\nunknown type, 4 bytes"
	);
}

#[test]
fn prompt_messages_show_their_role_and_embedded_resources() {
	let result: GetPromptResult = serde_json::from_value(json!({
		"messages": [
			{ "role": "user", "content": { "type": "text", "text": "Describe the places." } },
			{
				"role": "user",
				"content": {
					"type": "resource",
					"resource": { "uri": "location://places/p1", "text": "{\"name\":\"Big Ben\"}" }
				}
			},
			{ "role": "assistant", "content": { "type": "text", "text": "Sure." } }
		]
	}))
	.expect("a prompt result");
	assert_eq!(
		render::prompt(&result),
		"user:\nDescribe the places.\n\n\
		 user:\nresource: location://places/p1\n{\"name\":\"Big Ben\"}\n\n\
		 assistant:\nSure."
	);
}

#[test]
fn tools_show_their_name_title_and_annotations() {
	let schema = serde_json::Map::new();
	let tools = [
		Tool::new("measure_distance", "", schema.clone())
			.with_title("Measure distance")
			.with_annotations(
				ToolAnnotations::new()
					.read_only(true)
					.idempotent(true)
					.open_world(false),
			),
		Tool::new("delete_place", "", schema.clone())
			.with_annotations(ToolAnnotations::with_title("Delete place").destructive(true)),
		Tool::new("ping", "", schema),
	];
	assert_eq!(
		render::tools(&tools),
		"measure_distance  Measure distance  [read-only, idempotent]\n\
		 delete_place      Delete place  [destructive]\n\
		 ping"
	);
	assert_eq!(render::tools(&[]), "no tools");
}

#[test]
fn resources_show_their_uri_and_name() {
	let resources = [
		Resource::new("location://places/p1", "Big Ben"),
		Resource::new("location://places/p22", "Eiffel Tower"),
	];
	assert_eq!(
		render::resources(&resources),
		"location://places/p1   Big Ben\nlocation://places/p22  Eiffel Tower"
	);
	assert_eq!(render::resources(&[]), "no resources");
}

#[test]
fn templates_show_their_uri_template() {
	let templates = [
		ResourceTemplate::new("location://places/{id}", "place"),
		ResourceTemplate::new("location://jobs/{id}", "job"),
	];
	assert_eq!(
		render::templates(&templates),
		"location://places/{id}\nlocation://jobs/{id}"
	);
	assert_eq!(render::templates(&[]), "no resource templates");
}

#[test]
fn prompts_show_their_required_and_optional_arguments() {
	let prompts = [Prompt::new(
		"explore-place",
		None::<String>,
		Some(vec![
			PromptArgument::new("place").with_required(true),
			PromptArgument::new("radius"),
		]),
	)];
	assert_eq!(
		render::prompts(&prompts),
		"explore-place <place> [<radius>]"
	);
	assert_eq!(render::prompts(&[]), "no prompts");
}

#[test]
fn completions_show_the_values_then_the_total_and_whether_more_exist() {
	let all = CompletionInfo::with_all_values(vec!["ecef".to_owned(), "enu".to_owned()]).unwrap();
	assert_eq!(render::completion(&all), "ecef\nenu\n(total 2)");
	let some = CompletionInfo::with_pagination(vec!["a".to_owned()], Some(120), true).unwrap();
	assert_eq!(render::completion(&some), "a\n(total 120, more exist)");
	let bare = CompletionInfo::new(Vec::new()).unwrap();
	assert_eq!(render::completion(&bare), "no values");
}

fn server(version: ProtocolVersion, capabilities: ServerCapabilities) -> ServerPeerInfo {
	ServerPeerInfo::new(version, capabilities)
		.with_server_info(Implementation::new("location-mcp", "a1b2c3d"))
}

#[test]
fn the_banner_names_the_server_the_revision_the_transport_and_the_capabilities() {
	let mut extensions = ExtensionCapabilities::new();
	extensions.insert(
		"io.modelcontextprotocol/tasks".to_owned(),
		serde_json::Map::new(),
	);
	extensions.insert(
		"io.modelcontextprotocol/ui".to_owned(),
		serde_json::Map::new(),
	);
	let capabilities = ServerCapabilities::builder()
		.enable_extensions_with(extensions)
		.enable_logging()
		.enable_completions()
		.enable_prompts()
		.enable_resources()
		.enable_resources_subscribe()
		.enable_resources_list_changed()
		.enable_tools()
		.build();
	assert_eq!(
		render::banner(
			&server(ProtocolVersion::V_2025_11_25, capabilities),
			Transport::Http
		),
		"location-mcp a1b2c3d\n\
		 revision 2025-11-25 over Streamable HTTP\n\
		 capabilities: completions, logging, prompts, resources (subscribe, listChanged), tools\n\
		 extensions: io.modelcontextprotocol/tasks, io.modelcontextprotocol/ui"
	);
}

#[test]
fn the_banner_of_a_bare_server() {
	let bare = ServerPeerInfo::new(ProtocolVersion::V_2026_07_28, ServerCapabilities::default());
	assert_eq!(
		render::banner(&bare, Transport::Stdio),
		"unnamed server\nrevision 2026-07-28 over stdio\ncapabilities: none"
	);
}

#[test]
fn progress_shows_the_progress_the_total_and_the_message() {
	let token = ProgressToken(NumberOrString::Number(1));
	let full = ProgressNotificationParam::new(token.clone(), 120.0)
		.with_total(1000.0)
		.with_message("Converted 120 of 1000 points");
	assert_eq!(
		render::progress(&full),
		"progress 120/1000: Converted 120 of 1000 points"
	);
	assert_eq!(
		render::progress(&ProgressNotificationParam::new(token, 0.5)),
		"progress 0.5"
	);
}

#[test]
fn log_messages_show_the_level_the_logger_and_compact_data() {
	let message = LoggingMessageNotificationParam::new(
		LoggingLevel::Info,
		json!({ "message": "Created place", "id": "p1" }),
	)
	.with_logger("location-mcp");
	assert_eq!(
		render::log_message(&message),
		r#"log info location-mcp: {"id":"p1","message":"Created place"}"#
	);
	let anonymous = LoggingMessageNotificationParam::new(LoggingLevel::Warning, json!("down"));
	assert_eq!(render::log_message(&anonymous), r#"log warning: "down""#);
}

#[test]
fn a_protocol_error_shows_its_code_and_message() {
	let error = ServiceError::McpError(ErrorData::invalid_params("Unknown resource", None));
	assert_eq!(
		render::service_error(&error),
		"error -32602: Unknown resource"
	);
	assert_eq!(
		render::service_error(&ServiceError::TransportClosed),
		"error: Transport closed"
	);
}

#[test]
fn help_lists_every_command() {
	let help = render::help();
	for command in [
		"help",
		"info",
		"tools",
		"call",
		"resources",
		"templates",
		"read",
		"prompts",
		"prompt",
		"complete",
		"level",
		"subscribe",
		"unsubscribe",
		"quit",
	] {
		assert!(
			help.lines().any(|line| line.starts_with(command)),
			"{command}: {help}"
		);
	}
}

#[test]
fn a_task_shows_its_status_and_its_status_message() {
	let working = Task::new("t1", TaskStatus::Working, "", "").with_status_message("Queued");
	assert_eq!(render::task(&working), "task t1: working, Queued");
	let cancelled = Task::new("t1", TaskStatus::Cancelled, "", "");
	assert_eq!(render::task(&cancelled), "task t1: cancelled");
}

#[test]
fn a_task_error_shows_its_code_and_message() {
	let Value::Object(error) = json!({ "code": -32603, "message": "Internal error" }) else {
		unreachable!()
	};
	assert_eq!(render::task_error(&error), "error -32603: Internal error");
	let Value::Object(other) = json!({ "reason": "unknown" }) else {
		unreachable!()
	};
	assert_eq!(render::task_error(&other), r#"error: {"reason":"unknown"}"#);
}

#[test]
fn changes_show_the_uri_or_the_resource_list() {
	assert_eq!(
		render::resource_updated("location://places/p1"),
		"changed: location://places/p1"
	);
	assert_eq!(render::RESOURCE_LIST_CHANGED, "changed: the resource list");
}
