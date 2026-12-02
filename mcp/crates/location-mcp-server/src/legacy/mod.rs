//! The features MCP 2026-07-28 deprecates through SEP-2577 — logging, roots and sampling — as the
//! server offers them to clients of earlier revisions only.
//!
//! [`logging`] sends a legacy session the messages of the logger `location-mcp` at the level it
//! sets, [`roots`] widens `convert_file` by the roots a client declares, and [`sampling`] lets
//! `describe_place` ask the client's model. What a session keeps for them is a [`SessionState`],
//! held by the session's entry in the subscription hub.

// rmcp marks the APIs of the three features deprecated; they are used in this module only.
#![allow(deprecated)]

pub mod logging;
pub mod roots;
pub mod sampling;

use std::sync::Arc;

use rmcp::{RoleServer, service::RequestContext};

use logging::{LogSink, SessionLog};
use roots::SessionRoots;

/// What a legacy session keeps for the deprecated features: its log and the roots its client
/// declared. Clones share both.
///
/// The session's entry in the subscription hub holds it, and `call_tool` puts it in the context
/// of each legacy call, where [`SessionState::of`] finds it; a 2026-07-28 call has none.
#[derive(Clone)]
pub struct SessionState {
	pub log: SessionLog,
	pub roots: Arc<SessionRoots>,
}

impl SessionState {
	/// The state of a new session whose log messages go to `sink`, at the level `info`.
	#[must_use]
	pub fn new(sink: Arc<dyn LogSink>) -> Self {
		Self {
			log: SessionLog::new(sink),
			roots: Arc::default(),
		}
	}

	/// The state of the legacy session whose call `context` serves; `None` for a 2026-07-28 call.
	#[must_use]
	pub fn of(context: &RequestContext<RoleServer>) -> Option<Self> {
		context.extensions.get::<Self>().cloned()
	}
}
