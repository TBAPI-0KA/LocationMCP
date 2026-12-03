mod cancellation;
mod client;
mod commands;
mod config;
mod questions;
mod render;
mod repl;
mod session;
mod subscriptions;

use std::{
	collections::VecDeque,
	sync::{Arc, Mutex},
};

use location_demo::terminal::{Input, MockTerminal};

/// What a terminal printed, in order.
type Printed = Arc<Mutex<Vec<String>>>;

/// A terminal that reads `lines` in order and then the end of the input, and records what is
/// printed.
fn scripted_terminal(lines: &[&str]) -> (MockTerminal, Printed) {
	let inputs: Arc<Mutex<VecDeque<Input>>> = Arc::new(Mutex::new(
		lines
			.iter()
			.map(|line| Input::Line((*line).to_owned()))
			.collect(),
	));
	scripted_inputs(inputs)
}

/// A terminal that reads `inputs` in order and then the end of the input, and records what is
/// printed.
fn scripted_inputs(inputs: Arc<Mutex<VecDeque<Input>>>) -> (MockTerminal, Printed) {
	let printed: Printed = Arc::new(Mutex::new(Vec::new()));
	let mut terminal = MockTerminal::new();
	terminal
		.expect_read_line()
		.returning(move |_| inputs.lock().unwrap().pop_front().unwrap_or(Input::End));
	let recorded = Arc::clone(&printed);
	terminal
		.expect_print()
		.returning(move |text| recorded.lock().unwrap().push(text.to_owned()));
	(terminal, printed)
}

/// Everything printed, one print per line.
fn output(printed: &Printed) -> String {
	printed.lock().unwrap().join("\n")
}
