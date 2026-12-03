use std::sync::Arc;

use location_demo::{
	client::{CLIENT_NAME, DemoClient, Era},
	questions::MockUser,
	terminal::MockTerminal,
};
use rmcp::{
	ClientHandler,
	model::{
		ClientConfig, ElicitationCapability, FormElicitationCapability, ProtocolVersion,
		TASKS_EXTENSION_ID,
	},
};

fn info(era: Era) -> ClientConfig {
	DemoClient::new(
		era,
		Arc::new(MockUser::new()),
		Arc::new(MockTerminal::new()),
		&[],
	)
	.get_info()
}

fn form_elicitation() -> ElicitationCapability {
	ElicitationCapability::new().with_form(FormElicitationCapability::new())
}

#[test]
fn declares_form_elicitation_and_the_tasks_extension_on_2026_07_28() {
	let info = info(Era::Modern);
	assert_eq!(info.protocol_version, ProtocolVersion::V_2026_07_28);
	assert_eq!(info.capabilities.elicitation, Some(form_elicitation()));
	assert_eq!(info.capabilities.sampling, None);
	assert_eq!(info.capabilities.roots, None);
	let extensions = info.capabilities.extensions.expect("extensions");
	let identifiers: Vec<&str> = extensions.keys().map(String::as_str).collect();
	assert_eq!(identifiers, [TASKS_EXTENSION_ID]);
}

#[test]
fn declares_form_elicitation_sampling_and_fixed_roots_on_2025_11_25() {
	let info = info(Era::Legacy);
	assert_eq!(info.protocol_version, ProtocolVersion::V_2025_11_25);
	assert_eq!(info.capabilities.elicitation, Some(form_elicitation()));
	assert!(info.capabilities.sampling.is_some());
	let roots = info.capabilities.roots.expect("roots");
	assert_eq!(roots.list_changed, None);
	assert_eq!(info.capabilities.extensions, None);
}

#[test]
fn announces_itself_as_the_demo_host() {
	for era in [Era::Modern, Era::Legacy] {
		let info = info(era);
		assert_eq!(info.client_info.name, CLIENT_NAME);
		assert_eq!(info.client_info.version, env!("CARGO_PKG_VERSION"));
	}
}
