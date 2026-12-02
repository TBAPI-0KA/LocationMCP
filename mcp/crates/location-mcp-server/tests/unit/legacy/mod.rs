//! The deprecated features against mocked seams: the session log, the client's roots and sampling.

// The legacy features are built on rmcp's deprecated APIs, and so are their tests.
#![allow(deprecated)]

mod logging;
mod roots;
mod sampling;

use std::{
	future::ready,
	sync::{Arc, Mutex},
};

use location_mcp_server::legacy::logging::{LOGGER, LogSink, MockLogSink};
use rmcp::model::{LoggingLevel, LoggingMessageNotificationParam};

/// The messages a recording sink took.
pub type Recorded = Arc<Mutex<Vec<LoggingMessageNotificationParam>>>;

/// A sink that takes every message, and what it took.
pub fn recording() -> (Arc<dyn LogSink>, Recorded) {
	let recorded: Recorded = Arc::default();
	let taken = Arc::clone(&recorded);
	let mut sink = MockLogSink::new();
	sink.expect_send().returning(move |message| {
		taken.lock().unwrap().push(message);
		Box::pin(ready(Ok(())))
	});
	(Arc::new(sink), recorded)
}

/// The level and text of each message taken, in order; every message names the logger.
pub fn received(recorded: &Recorded) -> Vec<(LoggingLevel, String)> {
	recorded
		.lock()
		.unwrap()
		.iter()
		.map(|message| (message.level, text(message)))
		.collect()
}

/// The text of a message, which names the logger.
pub fn text(message: &LoggingMessageNotificationParam) -> String {
	assert_eq!(message.logger.as_deref(), Some(LOGGER));
	message.data.as_str().expect("a text message").to_owned()
}
