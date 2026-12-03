//! The host's commands, and the parsing of a line into one.

// rmcp marks logging deprecated; `level` sends it on 2025-11-25 only.
#![allow(deprecated)]

use rmcp::model::{JsonObject, LoggingLevel, Reference};
use serde_json::Value;

/// A command of the host, parsed.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
	Help,
	Info,
	Tools,
	Call {
		tool: String,
		arguments: JsonObject,
	},
	Resources,
	Templates,
	Read {
		uri: String,
	},
	Prompts,
	Prompt {
		name: String,
		arguments: JsonObject,
	},
	Complete {
		reference: Reference,
		argument: String,
		prefix: String,
	},
	Level(LoggingLevel),
	Subscribe {
		uri: String,
	},
	Unsubscribe {
		uri: String,
	},
	Quit,
}

/// Why a line is no command: what is wrong, and the usage where it helps.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct UsageError(String);

/// The commands with their arguments and what each does, in the order `help` lists them.
pub const COMMANDS: [(&str, &str); 14] = [
	("help", "these commands"),
	(
		"info",
		"the server, the protocol revision, the transport, and the server's instructions",
	),
	("tools", "the tools"),
	(
		"call <tool> [<arguments>]",
		"calls a tool; the arguments are a JSON object to the end of the line, {} when omitted",
	),
	("resources", "the resources"),
	("templates", "the resource templates"),
	("read <uri>", "reads a resource"),
	("prompts", "the prompts"),
	("prompt <name> [<argument>=<value> ...]", "gets a prompt"),
	(
		"complete <prompt or template> <argument> [<prefix>]",
		"completes an argument; a reference with :// is a resource template",
	),
	(
		"level <level>",
		"sets the level of the server's log messages, on 2025-11-25",
	),
	(
		"subscribe <uri>",
		"prints the changes of a resource as they arrive; as one command, until Ctrl+C",
	),
	(
		"unsubscribe <uri>",
		"stops printing the changes of a resource",
	),
	("quit", "ends the session, as the end of the input does"),
];

/// Parses `line`; `None` for a blank line.
///
/// # Errors
/// When the command is unknown, its words do not match its usage, or the arguments of `call` are
/// not a JSON object.
pub fn parse_line(line: &str) -> Result<Option<Command>, UsageError> {
	let line = line.trim();
	let Some(name) = line.split_whitespace().next() else {
		return Ok(None);
	};
	let rest = line[name.len()..].trim_start();
	let words: Vec<&str> = rest.split_whitespace().collect();
	let command = match name {
		"help" => none(name, &words, Command::Help)?,
		"info" => none(name, &words, Command::Info)?,
		"tools" => none(name, &words, Command::Tools)?,
		"resources" => none(name, &words, Command::Resources)?,
		"templates" => none(name, &words, Command::Templates)?,
		"prompts" => none(name, &words, Command::Prompts)?,
		"quit" => none(name, &words, Command::Quit)?,
		"call" => call(rest)?,
		"read" => match words.as_slice() {
			[uri] => Command::Read {
				uri: (*uri).to_owned(),
			},
			_ => return Err(usage("read <uri>")),
		},
		"prompt" => prompt(&words)?,
		"complete" => match words.as_slice() {
			[reference, argument] | [reference, argument, _] => Command::Complete {
				reference: if reference.contains("://") {
					Reference::for_resource(*reference)
				} else {
					Reference::for_prompt(*reference)
				},
				argument: (*argument).to_owned(),
				prefix: words.get(2).copied().unwrap_or_default().to_owned(),
			},
			_ => return Err(usage("complete <prompt or template> <argument> [<prefix>]")),
		},
		"level" => match words.as_slice() {
			[level] => Command::Level(logging_level(level)?),
			_ => return Err(usage("level <level>")),
		},
		"subscribe" => match words.as_slice() {
			[uri] => Command::Subscribe {
				uri: (*uri).to_owned(),
			},
			_ => return Err(usage("subscribe <uri>")),
		},
		"unsubscribe" => match words.as_slice() {
			[uri] => Command::Unsubscribe {
				uri: (*uri).to_owned(),
			},
			_ => return Err(usage("unsubscribe <uri>")),
		},
		_ => {
			return Err(UsageError(format!(
				"Unknown command `{name}`; `help` lists the commands."
			)));
		}
	};
	Ok(Some(command))
}

/// Parses the words of a command given on the command line, as the shell split them: they are
/// joined with spaces into the line a session would read.
///
/// # Errors
/// As [`parse_line`], and when the words hold no command.
pub fn parse_words(words: &[String]) -> Result<Command, UsageError> {
	parse_line(&words.join(" "))?.ok_or_else(|| UsageError("No command given.".to_owned()))
}

fn usage(synopsis: &str) -> UsageError {
	UsageError(format!("Usage: {synopsis}"))
}

/// `command`, when `words` is empty.
fn none(name: &str, words: &[&str], command: Command) -> Result<Command, UsageError> {
	if words.is_empty() {
		Ok(command)
	} else {
		Err(UsageError(format!("`{name}` takes no arguments.")))
	}
}

/// `call <tool> [<arguments>]`, from `rest`, the line after the command's name.
fn call(rest: &str) -> Result<Command, UsageError> {
	let Some(tool) = rest.split_whitespace().next() else {
		return Err(usage("call <tool> [<arguments>]"));
	};
	let json = rest[tool.len()..].trim();
	let arguments = if json.is_empty() {
		JsonObject::new()
	} else {
		match serde_json::from_str(json) {
			Ok(Value::Object(arguments)) => arguments,
			Ok(_) => {
				return Err(UsageError(
					"The arguments of `call` must be a JSON object.".to_owned(),
				));
			}
			Err(error) => {
				return Err(UsageError(format!(
					"The arguments of `call` are not valid JSON: {error}."
				)));
			}
		}
	};
	Ok(Command::Call {
		tool: tool.to_owned(),
		arguments,
	})
}

/// `prompt <name> [<argument>=<value> ...]`.
fn prompt(words: &[&str]) -> Result<Command, UsageError> {
	let synopsis = "prompt <name> [<argument>=<value> ...]";
	let Some((name, pairs)) = words.split_first() else {
		return Err(usage(synopsis));
	};
	let mut arguments = JsonObject::new();
	for pair in pairs {
		match pair.split_once('=') {
			Some((argument, value)) if !argument.is_empty() => {
				arguments.insert(argument.to_owned(), Value::String(value.to_owned()));
			}
			_ => {
				return Err(UsageError(format!(
					"`{pair}` is no <argument>=<value> pair. Usage: {synopsis}"
				)));
			}
		}
	}
	Ok(Command::Prompt {
		name: (*name).to_owned(),
		arguments,
	})
}

fn logging_level(word: &str) -> Result<LoggingLevel, UsageError> {
	Ok(match word {
		"debug" => LoggingLevel::Debug,
		"info" => LoggingLevel::Info,
		"notice" => LoggingLevel::Notice,
		"warning" => LoggingLevel::Warning,
		"error" => LoggingLevel::Error,
		"critical" => LoggingLevel::Critical,
		"alert" => LoggingLevel::Alert,
		"emergency" => LoggingLevel::Emergency,
		_ => {
			return Err(UsageError(format!(
				"`{word}` is no level: debug, info, notice, warning, error, critical, alert or \
				 emergency."
			)));
		}
	})
}
