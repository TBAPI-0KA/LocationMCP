//! The server's identity and version, the negotiated revision, and what it declares in each era.

use std::fs;

use crate::support::{Host, repository};

targets!(scenario: stdio_2026_07_28, stdio_2025_11_25, http_2026_07_28, http_2025_11_25);

async fn scenario(host: &Host) {
	let stamp = fs::read_to_string(repository().join("deploy/VERSION")).expect("deploy/VERSION");
	let version = stamp.split_whitespace().next().expect("the commit");
	let info = host.run("info").await.succeeded();
	let transport = if host.target.stdio() {
		"stdio"
	} else {
		"Streamable HTTP"
	};
	let logging = if host.target.legacy() {
		"logging, "
	} else {
		""
	};
	let own = info.own();
	assert_eq!(
		own[..4],
		[
			format!("location-mcp {version}"),
			format!("revision {} over {transport}", host.target.revision()),
			format!(
				"capabilities: completions, {logging}prompts, resources (subscribe, listChanged), tools"
			),
			"extensions: io.modelcontextprotocol/tasks, io.modelcontextprotocol/ui".to_owned(),
		],
		"{}",
		info.text()
	);
	assert!(
		info.contains("Location services on the WGS 84 datum"),
		"{}",
		info.text()
	);
}
