use std::sync::{Arc, Mutex};

use futures::StreamExt;
use location_demo::{
	connection::{Listening, MockConnection, Transport},
	questions::MockUser,
	repl,
	session::Session,
	terminal::Input,
};
use rmcp::model::{ProtocolVersion, ServerCapabilities, ServerPeerInfo, SubscriptionFilter};

use crate::{output, scripted_inputs, scripted_terminal};

#[tokio::test]
async fn runs_the_lines_after_the_banner_until_quit() {
	let (terminal, printed) = scripted_terminal(&["", "help", "bogus", "quit", "tools"]);
	let terminal = Arc::new(terminal);
	let mut connection = MockConnection::new();
	connection.expect_server().returning(|| {
		ServerPeerInfo::new(ProtocolVersion::V_2026_07_28, ServerCapabilities::default())
	});
	connection.expect_transport().return_const(Transport::Stdio);
	connection
		.expect_listen()
		.withf(|filter| {
			*filter
				== SubscriptionFilter::builder()
					.resources_list_changed()
					.build()
		})
		.times(1)
		.returning(|filter| {
			Ok(Listening {
				acknowledged: filter,
				notifications: futures::stream::pending().boxed(),
			})
		});
	// No other expectation: `tools`, after `quit`, must not run.
	let session = Session::new(
		Arc::new(connection),
		Arc::new(MockUser::new()),
		terminal.clone(),
	);
	repl::run(&session, terminal.as_ref()).await;
	let printed = output(&printed);
	assert!(
		printed.starts_with("unnamed server\nrevision 2026-07-28 over stdio"),
		"{printed}"
	);
	assert!(printed.contains("\nhelp "), "{printed}");
	assert!(printed.contains("Unknown command `bogus`"), "{printed}");
}

#[tokio::test]
async fn ends_with_the_input() {
	let (terminal, printed) = scripted_terminal(&["help"]);
	let terminal = Arc::new(terminal);
	let mut connection = MockConnection::new();
	connection.expect_server().returning(|| {
		ServerPeerInfo::new(ProtocolVersion::V_2025_11_25, ServerCapabilities::default())
	});
	connection.expect_transport().return_const(Transport::Http);
	let session = Session::new(
		Arc::new(connection),
		Arc::new(MockUser::new()),
		terminal.clone(),
	);
	repl::run(&session, terminal.as_ref()).await;
	assert!(output(&printed).contains("\nquit "));
}

#[tokio::test]
async fn ctrl_c_at_the_prompt_discards_the_line_and_the_session_goes_on() {
	let inputs = [Input::Interrupted, Input::Line("help".to_owned())];
	let (terminal, printed) = scripted_inputs(Arc::new(Mutex::new(inputs.into())));
	let terminal = Arc::new(terminal);
	let mut connection = MockConnection::new();
	connection.expect_server().returning(|| {
		ServerPeerInfo::new(ProtocolVersion::V_2025_11_25, ServerCapabilities::default())
	});
	connection.expect_transport().return_const(Transport::Http);
	let session = Session::new(
		Arc::new(connection),
		Arc::new(MockUser::new()),
		terminal.clone(),
	);
	repl::run(&session, terminal.as_ref()).await;
	assert!(
		output(&printed).contains(
			"
help "
		),
		"{}",
		output(&printed)
	);
}
