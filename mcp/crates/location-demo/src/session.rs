//! Running a command: its requests, the questions they raise, and its output.

use std::sync::Arc;

use rmcp::{
	ServiceError,
	model::{
		ArgumentInfo, CallToolRequestParams, CallToolResponse, InputRequest, InputRequiredResult,
		InputResponses, JsonObject,
	},
};

use crate::{
	commands::Command, connection::Connection, questions::User, render, terminal::Terminal,
};

/// The most `input_required` rounds of one call, as rmcp's own helper allows.
pub const MAX_ROUNDS: usize = 10;

/// How a command ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
	Succeeded,
	/// A usage error, a protocol error or an `isError` result.
	Failed,
}

/// Runs commands over a connection: it sends their requests, has the user answer the server's
/// questions, and prints through the terminal. The interactive session and the one command share
/// it.
pub struct Session {
	connection: Arc<dyn Connection>,
	user: Arc<dyn User>,
	terminal: Arc<dyn Terminal>,
}

impl Session {
	#[must_use]
	pub fn new(
		connection: Arc<dyn Connection>,
		user: Arc<dyn User>,
		terminal: Arc<dyn Terminal>,
	) -> Self {
		Self {
			connection,
			user,
			terminal,
		}
	}

	/// The banner: the server's name and version, the negotiated revision, the transport, and
	/// the server's capabilities and extensions.
	#[must_use]
	pub fn banner(&self) -> String {
		render::banner(&self.connection.server(), self.connection.transport())
	}

	/// Runs `command` and prints its output. `quit` is refused here: it ends an interactive
	/// session, which handles it.
	pub async fn run(&self, command: &Command) -> Outcome {
		let connection = self.connection.as_ref();
		match command {
			Command::Help => self.print(&render::help()),
			Command::Info => {
				let server = connection.server();
				self.terminal.print(&self.banner());
				if let Some(instructions) = &server.instructions {
					self.terminal.print(&format!("\n{instructions}"));
				}
				Outcome::Succeeded
			}
			Command::Tools => {
				self.show(connection.list_tools().await, |tools| render::tools(tools))
			}
			Command::Call { tool, arguments } => self.call(tool, arguments).await,
			Command::Resources => self.show(connection.list_resources().await, |resources| {
				render::resources(resources)
			}),
			Command::Templates => self
				.show(connection.list_resource_templates().await, |templates| {
					render::templates(templates)
				}),
			Command::Read { uri } => self.show(
				connection.read_resource(uri).await,
				render::resource_contents,
			),
			Command::Prompts => self.show(connection.list_prompts().await, |prompts| {
				render::prompts(prompts)
			}),
			Command::Prompt { name, arguments } => self.show(
				connection.get_prompt(name, arguments.clone()).await,
				render::prompt,
			),
			Command::Complete {
				reference,
				argument,
				prefix,
			} => self.show(
				connection
					.complete(reference.clone(), ArgumentInfo::new(argument, prefix))
					.await,
				render::completion,
			),
			Command::Level(level) => {
				if connection.server().protocol_version.has_initialize() {
					self.show(connection.set_level(*level).await, |()| {
						"Log level set.".to_owned()
					})
				} else {
					self.fail("Logging is offered on 2025-11-25 only; nothing was sent.")
				}
			}
			Command::Quit => self.fail("`quit` ends an interactive session, and none is open."),
		}
	}

	/// `tools/call`, sent again with the answers for each `input_required` round.
	async fn call(&self, tool: &str, arguments: &JsonObject) -> Outcome {
		let mut request =
			CallToolRequestParams::new(tool.to_owned()).with_arguments(arguments.clone());
		for _ in 0..MAX_ROUNDS {
			match self.connection.call_tool_once(request.clone()).await {
				Ok(CallToolResponse::Complete(result)) => {
					self.terminal.print(&render::tool_result(&result));
					return if result.is_error == Some(true) {
						Outcome::Failed
					} else {
						Outcome::Succeeded
					};
				}
				Ok(CallToolResponse::InputRequired(required)) => {
					match self.answer(required).await {
						Ok((responses, state)) => {
							request.input_responses = responses;
							request.request_state = state;
						}
						Err(problem) => return self.fail(&problem),
					}
				}
				// A task, which the host does not follow.
				Ok(_) => return self.fail("Unexpected response: the server answered with a task."),
				Err(error) => return self.fail(&render::service_error(&error)),
			}
		}
		self.fail(&format!(
			"The server still asked for input after {MAX_ROUNDS} rounds; the call is abandoned."
		))
	}

	/// The answers to the requests of `required`, in the order of their keys, and its state.
	async fn answer(
		&self,
		required: InputRequiredResult,
	) -> Result<(Option<InputResponses>, Option<String>), String> {
		let requests = required.input_requests.unwrap_or_default();
		if requests.is_empty() && required.request_state.is_none() {
			return Err(
				"Unexpected response: input_required without requests or state.".to_owned(),
			);
		}
		let mut responses = InputResponses::new();
		for (key, request) in requests {
			let InputRequest::Elicitation(request) = request else {
				return Err(format!(
					"The server asked `{key}` with a request other than a form, which this host \
					 does not declare."
				));
			};
			let answer = self.user.elicit(&request.params).await;
			let answer = serde_json::to_value(answer).expect("an answer serializes to JSON");
			responses.insert(key, answer);
		}
		Ok((
			(!responses.is_empty()).then_some(responses),
			required.request_state,
		))
	}

	/// Prints what `result` holds, or its error.
	fn show<T>(&self, result: Result<T, ServiceError>, text: impl FnOnce(&T) -> String) -> Outcome {
		match result {
			Ok(value) => self.print(&text(&value)),
			Err(error) => self.fail(&render::service_error(&error)),
		}
	}

	fn print(&self, text: &str) -> Outcome {
		self.terminal.print(text);
		Outcome::Succeeded
	}

	fn fail(&self, problem: &str) -> Outcome {
		self.terminal.print(problem);
		Outcome::Failed
	}
}
