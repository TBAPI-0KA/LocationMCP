//! The text the host prints for what the server answers and sends.

// rmcp marks logging deprecated; log messages arrive on 2025-11-25 only.
#![allow(deprecated)]

use rmcp::{
	ErrorData, ServiceError,
	model::{
		CallToolResult, CompletionInfo, ContentBlock, GetPromptResult, JsonObject, LoggingLevel,
		LoggingMessageNotificationParam, ProgressNotificationParam, Prompt, ReadResourceResult,
		Resource, ResourceContents, ResourceTemplate, Role, ServerPeerInfo, Task, TaskStatus, Tool,
	},
};
use serde_json::Value;

use crate::{commands::COMMANDS, connection::Transport};

/// What stands for content of a kind that rmcp adds after this host was written.
const UNSHOWN: &str = "(content of a kind this host does not show)";

/// What a change of the resource list prints.
pub const RESOURCE_LIST_CHANGED: &str = "changed: the resource list";

/// The commands, one per line.
#[must_use]
pub fn help() -> String {
	let width = COMMANDS
		.iter()
		.map(|(synopsis, _)| synopsis.len())
		.max()
		.unwrap_or(0);
	COMMANDS
		.iter()
		.map(|(synopsis, description)| format!("{synopsis:<width$}  {description}"))
		.collect::<Vec<_>>()
		.join("\n")
}

/// The server's name and version, the negotiated revision, the transport, the capabilities and
/// the extensions.
#[must_use]
pub fn banner(server: &ServerPeerInfo, transport: Transport) -> String {
	let identity = server.server_info.as_ref().map_or_else(
		|| "unnamed server".to_owned(),
		|info| format!("{} {}", info.name, info.version),
	);
	let mut lines = vec![
		identity,
		format!("revision {} over {transport}", server.protocol_version),
		format!("capabilities: {}", capabilities(server).join(", ")),
	];
	if let Some(extensions) = &server.capabilities.extensions
		&& !extensions.is_empty()
	{
		let identifiers: Vec<&str> = extensions.keys().map(String::as_str).collect();
		lines.push(format!("extensions: {}", identifiers.join(", ")));
	}
	lines.join("\n")
}

/// The capabilities a server declares, by name, with their options in parentheses.
fn capabilities(server: &ServerPeerInfo) -> Vec<String> {
	let declared = &server.capabilities;
	let with_options = |name: &str, options: &[(&str, Option<bool>)]| {
		let options: Vec<&str> = options
			.iter()
			.filter(|(_, value)| *value == Some(true))
			.map(|(option, _)| *option)
			.collect();
		if options.is_empty() {
			name.to_owned()
		} else {
			format!("{name} ({})", options.join(", "))
		}
	};
	let mut names = Vec::new();
	if declared.completions.is_some() {
		names.push("completions".to_owned());
	}
	if declared.logging.is_some() {
		names.push("logging".to_owned());
	}
	if let Some(prompts) = &declared.prompts {
		names.push(with_options(
			"prompts",
			&[("listChanged", prompts.list_changed)],
		));
	}
	if let Some(resources) = &declared.resources {
		names.push(with_options(
			"resources",
			&[
				("subscribe", resources.subscribe),
				("listChanged", resources.list_changed),
			],
		));
	}
	if let Some(tools) = &declared.tools {
		names.push(with_options(
			"tools",
			&[("listChanged", tools.list_changed)],
		));
	}
	names.extend(declared.extra.keys().cloned());
	if names.is_empty() {
		names.push("none".to_owned());
	}
	names
}

/// One tool per line: its name, its title, and the annotations that hold.
#[must_use]
pub fn tools(tools: &[Tool]) -> String {
	let rows = tools.iter().map(|tool| {
		let annotations = tool.annotations.as_ref();
		let title = tool
			.title
			.as_deref()
			.or_else(|| annotations.and_then(|annotations| annotations.title.as_deref()))
			.unwrap_or_default();
		let hints: Vec<&str> = annotations
			.into_iter()
			.flat_map(|annotations| {
				[
					("read-only", annotations.read_only_hint),
					("destructive", annotations.destructive_hint),
					("idempotent", annotations.idempotent_hint),
					("open-world", annotations.open_world_hint),
				]
			})
			.filter(|(_, hint)| *hint == Some(true))
			.map(|(name, _)| name)
			.collect();
		let hints = if hints.is_empty() {
			String::new()
		} else {
			format!("  [{}]", hints.join(", "))
		};
		(tool.name.to_string(), format!("{title}{hints}"))
	});
	table(&rows.collect::<Vec<_>>(), "no tools")
}

/// One resource per line: its URI and name.
#[must_use]
pub fn resources(resources: &[Resource]) -> String {
	let rows: Vec<(String, String)> = resources
		.iter()
		.map(|resource| (resource.uri.clone(), resource.name.clone()))
		.collect();
	table(&rows, "no resources")
}

/// One URI template per line.
#[must_use]
pub fn templates(templates: &[ResourceTemplate]) -> String {
	if templates.is_empty() {
		return "no resource templates".to_owned();
	}
	templates
		.iter()
		.map(|template| template.uri_template.clone())
		.collect::<Vec<_>>()
		.join("\n")
}

/// One prompt per line: its name and its arguments, required ones in angle brackets and
/// optional ones in square brackets.
#[must_use]
pub fn prompts(prompts: &[Prompt]) -> String {
	if prompts.is_empty() {
		return "no prompts".to_owned();
	}
	prompts
		.iter()
		.map(|prompt| {
			let arguments = prompt.arguments.iter().flatten().map(|argument| {
				if argument.required == Some(true) {
					format!(" <{}>", argument.name)
				} else {
					format!(" [<{}>]", argument.name)
				}
			});
			format!("{}{}", prompt.name, arguments.collect::<String>())
		})
		.collect::<Vec<_>>()
		.join("\n")
}

/// `rows` of two columns, the first padded; `empty` when there are none.
fn table(rows: &[(String, String)], empty: &str) -> String {
	if rows.is_empty() {
		return empty.to_owned();
	}
	let width = rows.iter().map(|(first, _)| first.len()).max().unwrap_or(0);
	rows.iter()
		.map(|(first, second)| {
			if second.is_empty() {
				first.clone()
			} else {
				format!("{first:<width$}  {second}")
			}
		})
		.collect::<Vec<_>>()
		.join("\n")
}

/// A tool's result: its content blocks in order, after `Error:` when it is an error. The
/// structured content is not printed: the first text block is its copy.
#[must_use]
pub fn tool_result(result: &CallToolResult) -> String {
	let blocks = result
		.content
		.iter()
		.map(content_block)
		.collect::<Vec<_>>()
		.join("\n");
	if result.is_error == Some(true) {
		format!("Error: {blocks}")
	} else {
		blocks
	}
}

/// A content block: text as it is, a link as its URI and name, an embedded resource as its URI
/// and text, and media as their type and size.
fn content_block(block: &ContentBlock) -> String {
	match block {
		ContentBlock::Text(text) => text.text.clone(),
		ContentBlock::ResourceLink(link) => format!("link: {} ({})", link.uri, link.name),
		ContentBlock::Resource(embedded) => match &embedded.resource {
			ResourceContents::TextResourceContents { uri, text, .. } => {
				format!("resource: {uri}\n{text}")
			}
			ResourceContents::BlobResourceContents {
				uri,
				mime_type,
				blob,
				..
			} => format!(
				"resource: {uri} ({})",
				sized(mime_type.as_deref(), decoded_size(blob))
			),
			_ => format!("resource: {UNSHOWN}"),
		},
		ContentBlock::Image(image) => {
			format!(
				"image: {}",
				sized(Some(&image.mime_type), decoded_size(&image.data))
			)
		}
		ContentBlock::Audio(audio) => {
			format!(
				"audio: {}",
				sized(Some(&audio.mime_type), decoded_size(&audio.data))
			)
		}
		_ => UNSHOWN.to_owned(),
	}
}

/// The contents of a resource: text, pretty-printed when it is JSON; a blob or an HTML document
/// as its MIME type and size.
#[must_use]
pub fn resource_contents(result: &ReadResourceResult) -> String {
	result
		.contents
		.iter()
		.map(|contents| match contents {
			ResourceContents::TextResourceContents {
				mime_type, text, ..
			} if mime_type
				.as_deref()
				.is_some_and(|mime_type| mime_type.starts_with("text/html")) =>
			{
				sized(mime_type.as_deref(), text.len())
			}
			ResourceContents::TextResourceContents { text, .. } => {
				serde_json::from_str::<Value>(text)
					.ok()
					.and_then(|json| serde_json::to_string_pretty(&json).ok())
					.unwrap_or_else(|| text.clone())
			}
			ResourceContents::BlobResourceContents {
				mime_type, blob, ..
			} => sized(mime_type.as_deref(), decoded_size(blob)),
			_ => UNSHOWN.to_owned(),
		})
		.collect::<Vec<_>>()
		.join("\n")
}

/// A prompt's messages, each after its role.
#[must_use]
pub fn prompt(result: &GetPromptResult) -> String {
	result
		.messages
		.iter()
		.map(|message| {
			let role = match message.role {
				Role::User => "user",
				Role::Assistant => "assistant",
			};
			format!("{role}:\n{}", content_block(&message.content))
		})
		.collect::<Vec<_>>()
		.join("\n\n")
}

/// The values of a completion, one per line, then the total and whether more exist when the
/// server gives them.
#[must_use]
pub fn completion(completion: &CompletionInfo) -> String {
	let mut lines = if completion.values.is_empty() {
		vec!["no values".to_owned()]
	} else {
		completion.values.clone()
	};
	let mut facts = Vec::new();
	if let Some(total) = completion.total {
		facts.push(format!("total {total}"));
	}
	if completion.has_more == Some(true) {
		facts.push("more exist".to_owned());
	}
	if !facts.is_empty() {
		lines.push(format!("({})", facts.join(", ")));
	}
	lines.join("\n")
}

/// `progress 120/1000: Converted 120 of 1000 points`.
#[must_use]
pub fn progress(progress: &ProgressNotificationParam) -> String {
	let total = progress
		.total
		.map_or_else(String::new, |total| format!("/{}", number(total)));
	let message = progress
		.message
		.as_ref()
		.map_or_else(String::new, |message| format!(": {message}"));
	format!("progress {}{total}{message}", number(progress.progress))
}

/// `log info location-mcp: <data>`, the data as compact JSON.
#[must_use]
pub fn log_message(message: &LoggingMessageNotificationParam) -> String {
	let level = match message.level {
		LoggingLevel::Debug => "debug",
		LoggingLevel::Info => "info",
		LoggingLevel::Notice => "notice",
		LoggingLevel::Warning => "warning",
		LoggingLevel::Error => "error",
		LoggingLevel::Critical => "critical",
		LoggingLevel::Alert => "alert",
		LoggingLevel::Emergency => "emergency",
	};
	match &message.logger {
		Some(logger) => format!("log {level} {logger}: {}", message.data),
		None => format!("log {level}: {}", message.data),
	}
}

/// A failed request: a protocol error as its code and message, any other failure as it is.
#[must_use]
pub fn service_error(error: &ServiceError) -> String {
	match error {
		ServiceError::McpError(error) => format!("error {}: {}", error.code.0, error.message),
		other => format!("error: {other}"),
	}
}

/// `task <id>: working, Converted 120 of 1000 points`: the status, and the status message when
/// the task has one.
#[must_use]
pub fn task(task: &Task) -> String {
	let status = match task.status {
		TaskStatus::Working => "working",
		TaskStatus::InputRequired => "input_required",
		TaskStatus::Completed => "completed",
		TaskStatus::Failed => "failed",
		TaskStatus::Cancelled => "cancelled",
		_ => "of an unknown status",
	};
	match &task.status_message {
		Some(message) => format!("task {}: {status}, {message}", task.task_id),
		None => format!("task {}: {status}", task.task_id),
	}
}

/// The error of a failed task: a JSON-RPC error as a protocol error, anything else as JSON.
#[must_use]
pub fn task_error(error: &JsonObject) -> String {
	let error = Value::Object(error.clone());
	match serde_json::from_value::<ErrorData>(error.clone()) {
		Ok(error) => service_error(&ServiceError::McpError(error)),
		Err(_) => format!("error: {error}"),
	}
}

/// `changed: location://places/<id>`.
#[must_use]
pub fn resource_updated(uri: &str) -> String {
	format!("changed: {uri}")
}

/// `<MIME type>, <size> bytes`.
fn sized(mime_type: Option<&str>, size: usize) -> String {
	format!("{}, {size} bytes", mime_type.unwrap_or("unknown type"))
}

/// The size of the data that `base64` encodes.
fn decoded_size(base64: &str) -> usize {
	let padding = base64
		.bytes()
		.rev()
		.take_while(|byte| *byte == b'=')
		.count();
	(base64.len() / 4 * 3).saturating_sub(padding)
}

/// A count without a fraction when it has none.
fn number(value: f64) -> String {
	if value.fract() == 0.0 && value.abs() < 1e15 {
		format!("{value:.0}")
	} else {
		value.to_string()
	}
}
