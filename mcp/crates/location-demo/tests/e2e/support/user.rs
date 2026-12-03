//! A user who answers from a script.

// rmcp marks sampling deprecated; the scripted user replies to it on 2025-11-25.
#![allow(deprecated)]

use std::{collections::VecDeque, sync::Mutex};

use async_trait::async_trait;
use location_demo::questions::User;
use rmcp::model::{
	CreateMessageRequestParams, ElicitRequestParams, ElicitResult, ElicitationAction,
};
use serde_json::Value;

use super::lock;

/// A user who answers forms from a queue, declining once it is empty, replies to sampling requests
/// from another, declining once it is empty, and records what the server asked.
#[derive(Default)]
pub struct ScriptedUser {
	answers: Mutex<VecDeque<ElicitResult>>,
	replies: Mutex<VecDeque<String>>,
	questions: Mutex<Vec<ElicitRequestParams>>,
	sampling_requests: Mutex<Vec<CreateMessageRequestParams>>,
}

impl ScriptedUser {
	/// Queues the answer to the next form.
	pub fn answer(&self, answer: ElicitResult) {
		lock(&self.answers).push_back(answer);
	}

	/// Queues the reply to the next sampling request.
	pub fn reply(&self, reply: &str) {
		lock(&self.replies).push_back(reply.to_owned());
	}

	/// Drops the answers not given yet.
	pub fn forget(&self) {
		lock(&self.answers).clear();
	}

	/// The forms the server asked, in order.
	pub fn questions(&self) -> Vec<ElicitRequestParams> {
		lock(&self.questions).clone()
	}

	/// The sampling requests the server sent, in order.
	pub fn sampling_requests(&self) -> Vec<CreateMessageRequestParams> {
		lock(&self.sampling_requests).clone()
	}
}

#[async_trait]
impl User for ScriptedUser {
	async fn elicit(&self, request: &ElicitRequestParams) -> ElicitResult {
		lock(&self.questions).push(request.clone());
		lock(&self.answers)
			.pop_front()
			.unwrap_or_else(|| ElicitResult::new(ElicitationAction::Decline))
	}

	async fn sample(&self, request: &CreateMessageRequestParams) -> Option<String> {
		lock(&self.sampling_requests).push(request.clone());
		lock(&self.replies).pop_front()
	}
}

/// The answer that accepts a form with `content`.
pub fn accept(content: Value) -> ElicitResult {
	ElicitResult::new(ElicitationAction::Accept).with_content(content)
}

/// The answer that declines a form.
pub fn decline() -> ElicitResult {
	ElicitResult::new(ElicitationAction::Decline)
}

/// The message and the field names of a form.
pub fn form(request: &ElicitRequestParams) -> (&str, Vec<&str>) {
	match request {
		ElicitRequestParams::FormElicitationParams {
			message,
			requested_schema,
			..
		} => (
			message,
			requested_schema
				.properties
				.keys()
				.map(String::as_str)
				.collect(),
		),
		other => panic!("a form, not {other:?}"),
	}
}
