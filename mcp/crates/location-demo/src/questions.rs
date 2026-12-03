//! What the server asks of the user: forms, and on 2025-11-25 the replies to sampling requests.

// rmcp marks sampling deprecated; the host answers it on 2025-11-25 only.
#![allow(deprecated)]

use std::sync::Arc;

use async_trait::async_trait;
use rmcp::model::{
	CreateMessageRequestParams, ElicitRequestParams, ElicitResult, ElicitationAction,
	ElicitationSchema, EnumSchema, JsonObject, MultiSelectEnumSchema, PrimitiveSchemaDefinition,
	Role, SamplingMessageContentBlock, SingleSelectEnumSchema,
};
use serde_json::{Number, Value};

use crate::terminal::{Input, Terminal};

/// The user, as the server reaches them through the host.
#[cfg_attr(feature = "mocks", mockall::automock)]
#[async_trait]
pub trait User: Send + Sync {
	/// The answer to `request`: a form, answered field by field, or a URL-mode request, which the
	/// host does not declare and declines.
	async fn elicit(&self, request: &ElicitRequestParams) -> ElicitResult;

	/// The reply to a sampling request; `None` declines it.
	async fn sample(&self, request: &CreateMessageRequestParams) -> Option<String>;
}

/// The prompt of every question.
const PROMPT: &str = "> ";

/// The user at the terminal.
pub struct TerminalUser {
	terminal: Arc<dyn Terminal>,
}

impl TerminalUser {
	#[must_use]
	pub fn new(terminal: Arc<dyn Terminal>) -> Self {
		Self { terminal }
	}

	/// The next line, or `None` when the input ends or the user presses Ctrl+C.
	async fn line(&self) -> Option<String> {
		match self.terminal.read_line(PROMPT).await {
			Input::Line(line) => Some(line),
			Input::Interrupted | Input::End => None,
		}
	}

	/// Accept, decline or cancel; `None` cancels.
	async fn action(&self) -> Option<ElicitationAction> {
		self.terminal.print("Accept, decline or cancel? [accept]");
		loop {
			match self.line().await?.trim().to_lowercase().as_str() {
				"" | "a" | "accept" => return Some(ElicitationAction::Accept),
				"d" | "decline" => return Some(ElicitationAction::Decline),
				"c" | "cancel" => return Some(ElicitationAction::Cancel),
				_ => self.terminal.print("Answer accept, decline or cancel."),
			}
		}
	}

	/// The content of an accepted form, field by field; `None` cancels.
	async fn fields(&self, schema: &ElicitationSchema) -> Option<JsonObject> {
		let mut content = JsonObject::new();
		for field in fields(schema) {
			self.terminal.print(&question(&field));
			loop {
				match field_value(&field, &self.line().await?) {
					Ok(Some(value)) => {
						content.insert(field.name.to_owned(), value);
						break;
					}
					Ok(None) => break,
					Err(reason) => self.terminal.print(&reason),
				}
			}
		}
		Some(content)
	}
}

#[async_trait]
impl User for TerminalUser {
	async fn elicit(&self, request: &ElicitRequestParams) -> ElicitResult {
		let ElicitRequestParams::FormElicitationParams {
			message,
			requested_schema,
			..
		} = request
		else {
			return ElicitResult::new(ElicitationAction::Decline);
		};
		self.terminal.print(message);
		match self.action().await {
			Some(ElicitationAction::Accept) => match self.fields(requested_schema).await {
				Some(content) => ElicitResult::new(ElicitationAction::Accept)
					.with_content(Value::Object(content)),
				None => ElicitResult::new(ElicitationAction::Cancel),
			},
			Some(action) => ElicitResult::new(action),
			None => ElicitResult::new(ElicitationAction::Cancel),
		}
	}

	async fn sample(&self, request: &CreateMessageRequestParams) -> Option<String> {
		self.terminal.print(&sampling_request(request));
		let reply = self.line().await?;
		let reply = reply.trim();
		(!reply.is_empty()).then(|| reply.to_owned())
	}
}

/// A field of a form.
#[derive(Debug, Clone, Copy)]
pub struct Field<'a> {
	pub name: &'a str,
	pub schema: &'a PrimitiveSchemaDefinition,
	pub required: bool,
}

/// The fields of `schema`, required ones first. A JSON object's members carry no intended order,
/// and a server that serializes its form through a sorted map sends them alphabetically, so the
/// required fields come in the order of `required`, which is a list, then the others in the order
/// they came over the wire.
#[must_use]
pub fn fields(schema: &ElicitationSchema) -> Vec<Field<'_>> {
	let required = schema.required.as_deref().unwrap_or_default();
	let wire = schema
		.property_order
		.iter()
		.flatten()
		.chain(schema.properties.keys());
	let mut names: Vec<&str> = Vec::with_capacity(schema.properties.len());
	for name in required.iter().chain(wire).map(String::as_str) {
		if schema.properties.contains_key(name) && !names.contains(&name) {
			names.push(name);
		}
	}
	names
		.into_iter()
		.map(|name| Field {
			name,
			schema: &schema.properties[name],
			required: required.iter().any(|field| field == name),
		})
		.collect()
}

/// The question for `field`: its title or name, its description, then in brackets its type,
/// bounds, allowed values and default, and whether it is required.
#[must_use]
pub fn question(field: &Field<'_>) -> String {
	let (title, description) = title_and_description(field.schema);
	let mut text = title.unwrap_or(field.name).to_owned();
	if let Some(description) = description {
		text.push_str(": ");
		text.push_str(description);
	}
	let mut facts = vec![type_name(field.schema).to_owned()];
	facts.extend(constraints(field.schema));
	if let Some(default) = default(field.schema) {
		facts.push(format!("default {}", plain(&default)));
	}
	if field.required {
		facts.push("required".to_owned());
	}
	format!("{text} [{}]", facts.join(", "))
}

/// The value of `field` that `input` gives: `Ok(None)` leaves an optional field out, and the error
/// is the reason to ask again. An empty input takes the default, leaves an optional field out, or
/// is asked again for a required one.
///
/// # Errors
/// When the input does not parse as the field's type, lies outside its bounds or allowed values,
/// or is empty for a required field without a default.
pub fn field_value(field: &Field<'_>, input: &str) -> Result<Option<Value>, String> {
	let input = input.trim();
	if input.is_empty() {
		return match default(field.schema) {
			Some(default) => Ok(Some(default)),
			None if field.required => Err(format!("{} is required.", field.name)),
			None => Ok(None),
		};
	}
	parse(field.schema, input).map(Some)
}

fn parse(schema: &PrimitiveSchemaDefinition, input: &str) -> Result<Value, String> {
	match schema {
		PrimitiveSchemaDefinition::String(string) => {
			let length = input.chars().count();
			if let Some(min) = string.min_length
				&& length < min as usize
			{
				return Err(format!("{input} is shorter than {min} characters."));
			}
			if let Some(max) = string.max_length
				&& length > max as usize
			{
				return Err(format!("{input} is longer than {max} characters."));
			}
			Ok(Value::String(input.to_owned()))
		}
		PrimitiveSchemaDefinition::Number(number) => {
			let value: f64 = input
				.parse()
				.ok()
				.filter(|value: &f64| value.is_finite())
				.ok_or_else(|| format!("{input} is not a number."))?;
			bounded(input, value, number.minimum, number.maximum)?;
			Number::from_f64(value)
				.map(Value::Number)
				.ok_or_else(|| format!("{input} is not a number."))
		}
		PrimitiveSchemaDefinition::Integer(integer) => {
			let value: i64 = input
				.parse()
				.map_err(|_| format!("{input} is not an integer."))?;
			bounded(input, value, integer.minimum, integer.maximum)?;
			Ok(Value::from(value))
		}
		PrimitiveSchemaDefinition::Boolean(_) => match input.to_lowercase().as_str() {
			"y" | "yes" | "true" => Ok(Value::Bool(true)),
			"n" | "no" | "false" => Ok(Value::Bool(false)),
			_ => Err(format!("{input} is not yes or no.")),
		},
		PrimitiveSchemaDefinition::Enum(EnumSchema::Multi(multi)) => {
			let (min, max) = match multi {
				MultiSelectEnumSchema::Untitled(untitled) => {
					(untitled.min_items, untitled.max_items)
				}
				MultiSelectEnumSchema::Titled(titled) => (titled.min_items, titled.max_items),
				_ => (None, None),
			};
			let chosen: Vec<&str> = input
				.split(',')
				.map(str::trim)
				.filter(|value| !value.is_empty())
				.collect();
			let allowed = allowed_values(schema);
			if let Some(value) = chosen.iter().find(|value| !allowed.contains(value)) {
				return Err(format!("{value} is not one of {}.", allowed.join(", ")));
			}
			let count = chosen.len() as u64;
			if let Some(min) = min
				&& count < min
			{
				return Err(format!("Choose at least {min}."));
			}
			if let Some(max) = max
				&& count > max
			{
				return Err(format!("Choose at most {max}."));
			}
			Ok(Value::Array(
				chosen
					.into_iter()
					.map(|value| Value::String(value.to_owned()))
					.collect(),
			))
		}
		PrimitiveSchemaDefinition::Enum(_) => {
			let allowed = allowed_values(schema);
			if allowed.contains(&input) {
				Ok(Value::String(input.to_owned()))
			} else {
				Err(format!("{input} is not one of {}.", allowed.join(", ")))
			}
		}
		_ => Err("This host cannot answer a field of this type.".to_owned()),
	}
}

/// Checks `value`, which `input` gave, against the bounds of its field.
fn bounded<T: PartialOrd + Copy + std::fmt::Display>(
	input: &str,
	value: T,
	minimum: Option<T>,
	maximum: Option<T>,
) -> Result<(), String> {
	if let Some(minimum) = minimum
		&& value < minimum
	{
		return Err(format!("{input} is below the minimum, {minimum}."));
	}
	if let Some(maximum) = maximum
		&& value > maximum
	{
		return Err(format!("{input} exceeds the maximum, {maximum}."));
	}
	Ok(())
}

fn title_and_description(schema: &PrimitiveSchemaDefinition) -> (Option<&str>, Option<&str>) {
	let (title, description) = match schema {
		PrimitiveSchemaDefinition::String(string) => (&string.title, &string.description),
		PrimitiveSchemaDefinition::Number(number) => (&number.title, &number.description),
		PrimitiveSchemaDefinition::Integer(integer) => (&integer.title, &integer.description),
		PrimitiveSchemaDefinition::Boolean(boolean) => (&boolean.title, &boolean.description),
		PrimitiveSchemaDefinition::Enum(EnumSchema::Single(SingleSelectEnumSchema::Untitled(
			single,
		))) => (&single.title, &single.description),
		PrimitiveSchemaDefinition::Enum(EnumSchema::Single(SingleSelectEnumSchema::Titled(
			single,
		))) => (&single.title, &single.description),
		PrimitiveSchemaDefinition::Enum(EnumSchema::Multi(MultiSelectEnumSchema::Untitled(
			multi,
		))) => (&multi.title, &multi.description),
		PrimitiveSchemaDefinition::Enum(EnumSchema::Multi(MultiSelectEnumSchema::Titled(
			multi,
		))) => (&multi.title, &multi.description),
		PrimitiveSchemaDefinition::Enum(EnumSchema::Legacy(legacy)) => {
			(&legacy.title, &legacy.description)
		}
		_ => return (None, None),
	};
	(title.as_deref(), description.as_deref())
}

fn type_name(schema: &PrimitiveSchemaDefinition) -> &'static str {
	match schema {
		PrimitiveSchemaDefinition::String(_) => "text",
		PrimitiveSchemaDefinition::Number(_) => "number",
		PrimitiveSchemaDefinition::Integer(_) => "integer",
		PrimitiveSchemaDefinition::Boolean(_) => "yes or no",
		PrimitiveSchemaDefinition::Enum(EnumSchema::Multi(_)) => "values separated by commas",
		PrimitiveSchemaDefinition::Enum(_) => "one value",
		_ => "unknown type",
	}
}

/// The bounds and the allowed values of a field, in words.
fn constraints(schema: &PrimitiveSchemaDefinition) -> Vec<String> {
	match schema {
		PrimitiveSchemaDefinition::String(string) => [
			string
				.min_length
				.map(|min| format!("at least {min} characters")),
			string
				.max_length
				.map(|max| format!("at most {max} characters")),
			string.format.map(|format| {
				format!(
					"format {}",
					plain(&serde_json::to_value(format).unwrap_or_default())
				)
			}),
		]
		.into_iter()
		.flatten()
		.collect(),
		PrimitiveSchemaDefinition::Number(number) => range(number.minimum, number.maximum),
		PrimitiveSchemaDefinition::Integer(integer) => range(integer.minimum, integer.maximum),
		PrimitiveSchemaDefinition::Enum(_) => {
			vec![format!("one of {}", allowed_values(schema).join(", "))]
		}
		_ => Vec::new(),
	}
}

fn range<T: std::fmt::Display>(minimum: Option<T>, maximum: Option<T>) -> Vec<String> {
	match (minimum, maximum) {
		(Some(minimum), Some(maximum)) => vec![format!("from {minimum} to {maximum}")],
		(Some(minimum), None) => vec![format!("at least {minimum}")],
		(None, Some(maximum)) => vec![format!("at most {maximum}")],
		(None, None) => Vec::new(),
	}
}

/// The values an enum field allows.
fn allowed_values(schema: &PrimitiveSchemaDefinition) -> Vec<&str> {
	let PrimitiveSchemaDefinition::Enum(schema) = schema else {
		return Vec::new();
	};
	match schema {
		EnumSchema::Single(SingleSelectEnumSchema::Untitled(single)) => {
			single.enum_.iter().map(String::as_str).collect()
		}
		EnumSchema::Single(SingleSelectEnumSchema::Titled(single)) => single
			.one_of
			.iter()
			.map(|value| value.const_.as_str())
			.collect(),
		EnumSchema::Multi(MultiSelectEnumSchema::Untitled(multi)) => {
			multi.items.enum_.iter().map(String::as_str).collect()
		}
		EnumSchema::Multi(MultiSelectEnumSchema::Titled(multi)) => multi
			.items
			.any_of
			.iter()
			.map(|value| value.const_.as_str())
			.collect(),
		EnumSchema::Legacy(legacy) => legacy.enum_.iter().map(String::as_str).collect(),
		_ => Vec::new(),
	}
}

/// The default of a field, as the value it answers.
fn default(schema: &PrimitiveSchemaDefinition) -> Option<Value> {
	match schema {
		PrimitiveSchemaDefinition::String(string) => string.default.clone().map(Value::String),
		PrimitiveSchemaDefinition::Number(number) => {
			number.default.and_then(Number::from_f64).map(Value::Number)
		}
		PrimitiveSchemaDefinition::Integer(integer) => integer.default.map(Value::from),
		PrimitiveSchemaDefinition::Boolean(boolean) => boolean.default.map(Value::Bool),
		PrimitiveSchemaDefinition::Enum(EnumSchema::Single(SingleSelectEnumSchema::Untitled(
			single,
		))) => single.default.clone().map(Value::String),
		PrimitiveSchemaDefinition::Enum(EnumSchema::Single(SingleSelectEnumSchema::Titled(
			single,
		))) => single.default.clone().map(Value::String),
		PrimitiveSchemaDefinition::Enum(EnumSchema::Multi(MultiSelectEnumSchema::Untitled(
			multi,
		))) => multi.default.clone().map(strings),
		PrimitiveSchemaDefinition::Enum(EnumSchema::Multi(MultiSelectEnumSchema::Titled(
			multi,
		))) => multi.default.clone().map(strings),
		PrimitiveSchemaDefinition::Enum(EnumSchema::Legacy(legacy)) => {
			legacy.default.clone().map(Value::String)
		}
		_ => None,
	}
}

fn strings(values: Vec<String>) -> Value {
	Value::Array(values.into_iter().map(Value::String).collect())
}

/// A value as a user types it: strings without quotes, numbers without a fraction when they have
/// none, booleans as yes or no, lists separated by commas.
fn plain(value: &Value) -> String {
	match value {
		Value::String(text) => text.clone(),
		Value::Bool(true) => "yes".to_owned(),
		Value::Bool(false) => "no".to_owned(),
		Value::Number(number) => number
			.as_f64()
			.filter(|value| value.fract() == 0.0 && value.abs() < 1e15)
			.map_or_else(|| number.to_string(), |value| format!("{value:.0}")),
		Value::Array(values) => values.iter().map(plain).collect::<Vec<_>>().join(", "),
		other => other.to_string(),
	}
}

/// A sampling request as the user reads it: the system prompt, each message with its role, and
/// the token limit, then how to answer.
#[must_use]
pub fn sampling_request(request: &CreateMessageRequestParams) -> String {
	let mut lines = vec![format!(
		"The server asks for a model's reply of at most {} tokens.",
		request.max_tokens
	)];
	if let Some(system) = &request.system_prompt {
		lines.push(format!("system: {system}"));
	}
	for message in &request.messages {
		let role = match message.role {
			Role::User => "user",
			Role::Assistant => "assistant",
		};
		let content: Vec<String> = message
			.content
			.iter()
			.map(|block| match block {
				SamplingMessageContentBlock::Text(text) => text.text.clone(),
				SamplingMessageContentBlock::Image(image) => {
					format!("(image, {})", image.mime_type)
				}
				SamplingMessageContentBlock::Audio(audio) => {
					format!("(audio, {})", audio.mime_type)
				}
				_ => "(a tool call or result)".to_owned(),
			})
			.collect();
		lines.push(format!("{role}: {}", content.join(" ")));
	}
	lines.push("Type the reply; an empty line declines.".to_owned());
	lines.join("\n")
}
