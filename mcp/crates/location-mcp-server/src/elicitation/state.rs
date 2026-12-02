//! The `requestState` of a question asked with an `input_required` result. The client echoes it
//! untrusted, so it is sealed with HMAC-SHA256 over the question's flow, bound to the tool and to
//! a digest of the call's arguments, and opens for a limited time. It is signed, not encrypted:
//! it holds nothing but the flow's name.

use std::{sync::Arc, time::Duration};

use rmcp::model::{JsonObject, RequestStateCodec, RequestStateError, SealOptions};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::Flow;

/// How long a sealed state opens in the server: 10 minutes.
pub const STATE_TTL: Duration = Duration::from_secs(600);

/// Why a state does not open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejected {
	/// Not sealed with this key for this tool and these arguments: malformed, altered, sealed by a
	/// process with another key, or sealed for another call.
	Invalid,
	/// Sealed longer ago than it opens for.
	Expired,
	/// Sealed for the other question.
	OtherFlow,
}

/// Seals and opens the states of questions. The composition root builds it once; its clones share
/// the key.
#[derive(Debug, Clone)]
pub struct RequestStates {
	codec: Arc<RequestStateCodec>,
	ttl: Duration,
}

/// What a state holds.
#[derive(Serialize, Deserialize)]
struct Payload {
	flow: Flow,
}

impl RequestStates {
	/// States sealed with `codec` that open for `ttl`, [`STATE_TTL`] in the server.
	#[must_use]
	pub fn new(codec: RequestStateCodec, ttl: Duration) -> Self {
		Self {
			codec: Arc::new(codec),
			ttl,
		}
	}

	/// The state of the question `flow`, asked in a call of `tool` with `arguments`.
	#[must_use]
	pub fn seal(&self, flow: Flow, tool: &str, arguments: &JsonObject) -> String {
		let binding = binding(tool, arguments);
		let options = SealOptions::new().associated_data(&binding).ttl(self.ttl);
		self.codec.seal_with(&payload(flow), &options)
	}

	/// Opens `state` as the state of the question `flow` in a call of `tool` with `arguments`.
	///
	/// # Errors
	/// See [`Rejected`].
	pub fn open(
		&self,
		state: &str,
		flow: Flow,
		tool: &str,
		arguments: &JsonObject,
	) -> Result<(), Rejected> {
		let payload: Payload = self
			.codec
			.open_json_with(state, &binding(tool, arguments))
			.map_err(|error| match error {
				RequestStateError::Expired => Rejected::Expired,
				_ => Rejected::Invalid,
			})?;
		if payload.flow == flow {
			Ok(())
		} else {
			Err(Rejected::OtherFlow)
		}
	}
}

/// The SHA-256 digest of `arguments` as canonical JSON: object members sorted by key, nothing
/// between tokens. The order is made explicit, so the digest does not depend on whether
/// `serde_json` keeps the members in insertion order.
#[must_use]
pub fn digest(arguments: &JsonObject) -> [u8; 32] {
	let mut text = String::new();
	write_object(arguments, &mut text);
	Sha256::digest(text.as_bytes()).into()
}

/// What a state is bound to: the tool, a zero byte, and the digest of the arguments.
fn binding(tool: &str, arguments: &JsonObject) -> Vec<u8> {
	let mut binding = Vec::with_capacity(tool.len() + 33);
	binding.extend_from_slice(tool.as_bytes());
	binding.push(0);
	binding.extend_from_slice(&digest(arguments));
	binding
}

fn payload(flow: Flow) -> Vec<u8> {
	serde_json::to_vec(&Payload { flow }).expect("a flow serializes to JSON")
}

fn write_object(members: &JsonObject, text: &mut String) {
	let mut members: Vec<(&String, &Value)> = members.iter().collect();
	members.sort_unstable_by_key(|(key, _)| *key);
	text.push('{');
	for (index, (key, value)) in members.into_iter().enumerate() {
		if index > 0 {
			text.push(',');
		}
		text.push_str(&Value::from(key.as_str()).to_string());
		text.push(':');
		write_value(value, text);
	}
	text.push('}');
}

fn write_value(value: &Value, text: &mut String) {
	match value {
		Value::Object(members) => write_object(members, text),
		Value::Array(items) => {
			text.push('[');
			for (index, item) in items.iter().enumerate() {
				if index > 0 {
					text.push(',');
				}
				write_value(item, text);
			}
			text.push(']');
		}
		scalar => text.push_str(&scalar.to_string()),
	}
}
