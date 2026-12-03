//! Running a command: its requests, the questions they raise, and its output.

use std::{sync::Arc, time::Duration};

use rmcp::{
	ServiceError,
	model::{
		ArgumentInfo, CallToolRequestParams, CallToolResponse, CallToolResult, GetTaskResult,
		InputRequest, InputRequiredResult, InputResponses, JsonObject, Task, TaskPayload,
	},
};
use serde_json::Value;

use crate::{
	cancellation::Cancellation, commands::Command, connection::Connection, questions::User, render,
	subscriptions::Subscriptions, terminal::Terminal,
};

/// The most `input_required` rounds of one call, as rmcp's own helper allows.
pub const MAX_ROUNDS: usize = 10;

/// How often a task that suggests no interval is read.
pub const POLL_INTERVAL: Duration = Duration::from_secs(1);

/// What a cancelled request prints.
pub const CANCELLED: &str = "cancelled";

/// How a command ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
	Succeeded,
	/// A usage error, a protocol error, an `isError` result, or a task that failed or that
	/// another client cancelled.
	Failed,
	/// Cancelled by the user.
	Cancelled,
}

/// Runs commands over a connection: it sends their requests, has the user answer the server's
/// questions, follows tasks, keeps the subscriptions, and prints through the terminal. The
/// interactive session and the one command share it.
pub struct Session {
	connection: Arc<dyn Connection>,
	user: Arc<dyn User>,
	terminal: Arc<dyn Terminal>,
	subscriptions: Subscriptions,
}

impl Session {
	#[must_use]
	pub fn new(
		connection: Arc<dyn Connection>,
		user: Arc<dyn User>,
		terminal: Arc<dyn Terminal>,
	) -> Self {
		let subscriptions = Subscriptions::new(Arc::clone(&connection), Arc::clone(&terminal));
		Self {
			connection,
			user,
			terminal,
			subscriptions,
		}
	}

	/// The resources the session follows.
	#[must_use]
	pub fn subscriptions(&self) -> &Subscriptions {
		&self.subscriptions
	}

	/// The banner: the server's name and version, the negotiated revision, the transport, and
	/// the server's capabilities and extensions.
	#[must_use]
	pub fn banner(&self) -> String {
		render::banner(&self.connection.server(), self.connection.transport())
	}

	/// Runs `command` and prints its output, until `cancellation`: a request is then abandoned,
	/// and a task is cancelled with `tasks/cancel` and followed to its end. `quit` is refused here:
	/// it ends an interactive session, which handles it.
	pub async fn run(&self, command: &Command, cancellation: &Cancellation) -> Outcome {
		// A call watches the cancellation itself, since a task outlives it.
		let abandons = !matches!(command, Command::Call { .. });
		tokio::select! {
			biased;
			() = cancellation.cancelled(), if abandons => self.abandoned(),
			outcome = self.request(command, cancellation) => outcome,
		}
	}

	/// Runs the one command of the command line as [`Self::run`] does, except for two commands:
	/// `subscribe` then prints the changes until `cancellation` and succeeds, and `unsubscribe` is
	/// refused, since the one command follows nothing.
	pub async fn run_once(&self, command: &Command, cancellation: &Cancellation) -> Outcome {
		match command {
			Command::Subscribe { .. } => {
				let outcome = self.run(command, cancellation).await;
				if outcome == Outcome::Succeeded {
					cancellation.cancelled().await;
				}
				self.subscriptions.close().await;
				outcome
			}
			Command::Unsubscribe { .. } => self.fail(
				"`unsubscribe` stops a subscription of an interactive session, and none is open.",
			),
			_ => self.run(command, cancellation).await,
		}
	}

	async fn request(&self, command: &Command, cancellation: &Cancellation) -> Outcome {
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
			Command::Call { tool, arguments } => self.call(tool, arguments, cancellation).await,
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
			Command::Subscribe { uri } => self.subscriptions.subscribe(uri).await,
			Command::Unsubscribe { uri } => self.subscriptions.unsubscribe(uri).await,
			Command::Quit => self.fail("`quit` ends an interactive session, and none is open."),
		}
	}

	/// `tools/call`, sent again with the answers for each `input_required` round, and abandoned
	/// when cancelled; a task is followed.
	async fn call(
		&self,
		tool: &str,
		arguments: &JsonObject,
		cancellation: &Cancellation,
	) -> Outcome {
		let mut request =
			CallToolRequestParams::new(tool.to_owned()).with_arguments(arguments.clone());
		for _ in 0..MAX_ROUNDS {
			let response = tokio::select! {
				biased;
				() = cancellation.cancelled() => return self.abandoned(),
				response = self.connection.call_tool_once(request.clone()) => response,
			};
			match response {
				Ok(CallToolResponse::Complete(result)) => return self.tool_result(&result),
				Ok(CallToolResponse::InputRequired(required)) => {
					// A question is cancelled by its own Ctrl+C, which the line editor reads.
					match self.answer(required).await {
						Ok((responses, state)) => {
							request.input_responses = responses;
							request.request_state = state;
						}
						Err(problem) => return self.fail(&problem),
					}
				}
				Ok(CallToolResponse::Task(created)) => {
					return self.follow(created.task, cancellation).await;
				}
				Ok(_) => return self.fail("Unexpected response to the call."),
				Err(error) => return self.fail(&render::service_error(&error)),
			}
		}
		self.fail(&format!(
			"The server still asked for input after {MAX_ROUNDS} rounds; the call is abandoned."
		))
	}

	/// Reads `task` at its poll interval until its status is terminal, and prints each status or
	/// status message that differs from the last one printed, then the task's end. The first
	/// cancellation sends `tasks/cancel` and goes on following; the second stops the following and
	/// leaves the task to the server.
	async fn follow(&self, task: Task, cancellation: &Cancellation) -> Outcome {
		let id = task.task_id.clone();
		let mut shown = render::task(&task);
		self.terminal.print(&shown);
		let mut interval = poll_interval(&task);
		let mut cancelling = false;
		loop {
			// The user's cancellations come before the poll.
			tokio::select! {
				biased;
				() = cancellation.stopped() => return self.stopped(&id),
				() = cancellation.cancelled(), if !cancelling => {
					cancelling = true;
					// A task that cannot be cancelled is followed to its end all the same.
					if let Err(error) = self.connection.cancel_task(&id).await {
						self.terminal.print(&render::service_error(&error));
					}
				}
				() = tokio::time::sleep(interval) => {}
			}
			let read = tokio::select! {
				biased;
				() = cancellation.stopped() => return self.stopped(&id),
				read = self.connection.get_task(&id) => read,
			};
			let GetTaskResult { task: detailed, .. } = match read {
				Ok(read) => read,
				Err(error) => return self.fail(&render::service_error(&error)),
			};
			let line = render::task(&detailed.task);
			if line != shown {
				self.terminal.print(&line);
				shown = line;
			}
			interval = poll_interval(&detailed.task);
			match detailed.payload {
				TaskPayload::Completed { result } => {
					return match serde_json::from_value::<CallToolResult>(Value::Object(result)) {
						Ok(result) => self.tool_result(&result),
						Err(error) => self.fail(&format!(
							"The result of task {id} is no tool result: {error}."
						)),
					};
				}
				TaskPayload::Failed { error } => return self.fail(&render::task_error(&error)),
				TaskPayload::Cancelled => {
					return if cancelling {
						Outcome::Cancelled
					} else {
						Outcome::Failed
					};
				}
				_ => {}
			}
		}
	}

	/// Prints a tool's result; an `isError` one fails the command.
	fn tool_result(&self, result: &CallToolResult) -> Outcome {
		self.terminal.print(&render::tool_result(result));
		if result.is_error == Some(true) {
			Outcome::Failed
		} else {
			Outcome::Succeeded
		}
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

	fn abandoned(&self) -> Outcome {
		self.terminal.print(CANCELLED);
		Outcome::Cancelled
	}

	fn stopped(&self, id: &str) -> Outcome {
		self.terminal.print(&format!(
			"Stopped following task {id}; it is left to the server."
		));
		Outcome::Cancelled
	}
}

/// The interval `task` suggests, or [`POLL_INTERVAL`].
fn poll_interval(task: &Task) -> Duration {
	task.poll_interval_ms
		.map_or(POLL_INTERVAL, Duration::from_millis)
}
