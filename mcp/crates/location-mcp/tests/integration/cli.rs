//! The built binary: configuration errors, the stdio transport, and serving without the service.

use std::{
	io::Write,
	process::{Command, Output, Stdio},
};

use location_mcp_server::tools::errors::SERVICE_UNAVAILABLE;
use serde_json::{Value, json};

const BINARY: &str = env!("CARGO_BIN_EXE_location-mcp");

fn run(arguments: &[&str]) -> Output {
	Command::new(BINARY)
		.args(arguments)
		.stdin(Stdio::null())
		.output()
		.expect("run location-mcp")
}

#[test]
fn starts_only_with_a_config_argument() {
	let output = run(&["serve", "--transport", "stdio"]);
	assert!(!output.status.success());
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert!(stderr.contains("--config"), "{stderr}");
	assert!(stderr.contains("Usage"), "{stderr}");
}

#[test]
fn rejects_an_unknown_key_naming_it() {
	let directory = tempfile::tempdir().expect("temporary directory");
	let config = crate::support::write_config(
		directory.path(),
		"127.0.0.1:1".parse().unwrap(),
		crate::support::free_address(),
	);
	let mut text = std::fs::read_to_string(&config).expect("read configuration");
	text.push_str("\n[extra]\nkey = 1\n");
	std::fs::write(&config, text).expect("write configuration");

	let output = run(&[
		"serve",
		"--transport",
		"stdio",
		"--config",
		config.to_str().expect("utf-8 path"),
	]);
	assert!(!output.status.success());
	assert_eq!(output.stdout.len(), 0);
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert!(stderr.contains("extra"), "{stderr}");
}

#[test]
fn stdio_carries_only_json_rpc_on_stdout_and_logs_on_stderr() {
	let directory = tempfile::tempdir().expect("temporary directory");
	let config = crate::support::write_config(
		directory.path(),
		"127.0.0.1:1".parse().unwrap(),
		crate::support::free_address(),
	);
	let mut child = Command::new(BINARY)
		.args(["serve", "--transport", "stdio", "--config"])
		.arg(&config)
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn()
		.expect("spawn location-mcp");

	let request = r#"{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientInfo":{"name":"test","version":"0"},"io.modelcontextprotocol/clientCapabilities":{}}}}"#;
	let mut stdin = child.stdin.take().expect("stdin");
	writeln!(stdin, "{request}").expect("write request");
	// Closing stdin ends the session once the request is answered.
	drop(stdin);
	let output = child.wait_with_output().expect("wait for location-mcp");
	assert!(output.status.success(), "{}", output.status);

	let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
	let lines: Vec<&str> = stdout.lines().collect();
	assert!(!lines.is_empty(), "no response on stdout");
	for line in &lines {
		let message: Value = serde_json::from_str(line).expect("every stdout line is JSON");
		assert_eq!(message["jsonrpc"], "2.0", "{line}");
	}
	let reply: Value = serde_json::from_str(lines[0]).expect("JSON");
	assert_eq!(reply["id"], 1, "{reply}");
	let server_info = &reply["result"]["_meta"]["io.modelcontextprotocol/serverInfo"];
	assert_eq!(server_info["name"], "location-mcp", "{reply}");

	let stderr = String::from_utf8_lossy(&output.stderr);
	assert!(stderr.contains("serving MCP on stdio"), "{stderr}");
}

#[test]
fn serves_discovery_and_tools_while_the_service_is_down() {
	let directory = tempfile::tempdir().expect("temporary directory");
	let service = crate::support::free_address();
	let config =
		crate::support::write_config(directory.path(), "127.0.0.1:1".parse().unwrap(), service);
	let mut child = Command::new(BINARY)
		.args(["serve", "--transport", "stdio", "--config"])
		.arg(&config)
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::null())
		.spawn()
		.expect("spawn location-mcp");

	let meta = json!({
		"io.modelcontextprotocol/protocolVersion": "2026-07-28",
		"io.modelcontextprotocol/clientInfo": { "name": "test", "version": "0" },
		"io.modelcontextprotocol/clientCapabilities": {},
	});
	let vertices = json!([
		{ "latitude": 0, "longitude": 0 },
		{ "latitude": 0, "longitude": 1 },
		{ "latitude": 1, "longitude": 1 },
	]);
	let requests = [
		json!({ "jsonrpc": "2.0", "id": 1, "method": "server/discover", "params": { "_meta": meta } }),
		json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": { "_meta": meta } }),
		json!({
			"jsonrpc": "2.0",
			"id": 3,
			"method": "tools/call",
			"params": { "_meta": meta, "name": "measure_area", "arguments": { "vertices": vertices } },
		}),
	];
	let mut stdin = child.stdin.take().expect("stdin");
	for request in &requests {
		writeln!(stdin, "{request}").expect("write request");
	}
	// Closing stdin ends the session once the requests are answered.
	drop(stdin);
	let output = child.wait_with_output().expect("wait for location-mcp");
	assert!(output.status.success(), "{}", output.status);

	let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
	let reply = |id: u64| -> Value {
		stdout
			.lines()
			.map(|line| serde_json::from_str::<Value>(line).expect("JSON"))
			.find(|message| message["id"] == id)
			.unwrap_or_else(|| panic!("no reply {id}: {stdout}"))
	};
	assert_eq!(reply(1)["result"]["resultType"], "complete");
	let tools = reply(2)["result"]["tools"].as_array().map_or(0, Vec::len);
	assert_eq!(tools, 11);
	let call = &reply(3)["result"];
	assert_eq!(call["isError"], true, "{call}");
	assert_eq!(call["content"][0]["text"], SERVICE_UNAVAILABLE, "{call}");
	assert!(!call.to_string().contains(&service.to_string()), "{call}");
}
