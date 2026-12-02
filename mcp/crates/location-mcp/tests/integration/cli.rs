//! The built binary: configuration errors, the stdio transport, and serving without the service.

use std::{
	io::Write,
	path::Path,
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
fn a_request_state_key_shorter_than_32_bytes_stops_the_server_naming_it() {
	let directory = tempfile::tempdir().expect("temporary directory");
	let config = crate::support::write_config(
		directory.path(),
		"127.0.0.1:1".parse().unwrap(),
		crate::support::free_address(),
	);
	let text = std::fs::read_to_string(&config).expect("read configuration");
	// 16 bytes.
	let text = text.replace(
		crate::support::REQUEST_STATE_KEY_BASE64,
		"BwcHBwcHBwcHBwcHBwcHBw==",
	);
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
	assert!(stderr.contains("request_state.key"), "{stderr}");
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

/// The reply to `request`, a JSON-RPC request with id 1, from a server process of its own over
/// stdio, configured by `config`.
fn reply_from_a_new_process(config: &Path, request: &Value) -> Value {
	let mut child = Command::new(BINARY)
		.args(["serve", "--transport", "stdio", "--config"])
		.arg(config)
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::null())
		.spawn()
		.expect("spawn location-mcp");
	let mut stdin = child.stdin.take().expect("stdin");
	writeln!(stdin, "{request}").expect("write request");
	// Closing stdin ends the session once the request is answered.
	drop(stdin);
	let output = child.wait_with_output().expect("wait for location-mcp");
	assert!(output.status.success(), "{}", output.status);
	let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
	stdout
		.lines()
		.map(|line| serde_json::from_str::<Value>(line).expect("JSON"))
		.find(|message| message["id"] == 1)
		.unwrap_or_else(|| panic!("no reply: {stdout}"))
}

/// A 2026-07-28 call of `convert_coordinates` to `enu` without origin, from a client that declares
/// form elicitation; a retry adds `retry`'s members to the parameters.
fn enu_conversion(retry: &Value) -> Value {
	let mut params = json!({
		"_meta": {
			"io.modelcontextprotocol/protocolVersion": "2026-07-28",
			"io.modelcontextprotocol/clientInfo": { "name": "test", "version": "0" },
			"io.modelcontextprotocol/clientCapabilities": { "elicitation": {} },
		},
		"name": "convert_coordinates",
		"arguments": {
			"from": "llh",
			"to": "enu",
			"point": { "latitude": 48.8606, "longitude": 2.3376 },
		},
	});
	for (key, value) in retry.as_object().expect("an object") {
		params[key] = value.clone();
	}
	json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params })
}

/// The answer to a retry of the question one process asked, sent to another process.
fn retried_at_another_process(config: &Path) -> Value {
	let first = reply_from_a_new_process(config, &enu_conversion(&json!({})));
	assert_eq!(first["result"]["resultType"], "input_required", "{first}");
	let state = first["result"]["requestState"].clone();
	let retry = json!({
		"requestState": state,
		"inputResponses": {
			"origin": { "action": "accept", "content": { "latitude": 48.8584, "longitude": 2.2945 } },
		},
	});
	reply_from_a_new_process(config, &enu_conversion(&retry))
}

#[test]
fn processes_that_share_the_configured_key_accept_each_others_states() {
	let directory = tempfile::tempdir().expect("temporary directory");
	let config = crate::support::write_config(
		directory.path(),
		"127.0.0.1:1".parse().unwrap(),
		crate::support::free_address(),
	);
	let reply = retried_at_another_process(&config);
	// The answer is taken: the conversion goes on to the service, which is down.
	let result = &reply["result"];
	assert_eq!(result["isError"], true, "{reply}");
	assert_eq!(result["content"][0]["text"], SERVICE_UNAVAILABLE, "{reply}");
}

#[test]
fn processes_with_keys_of_their_own_ask_again() {
	let directory = tempfile::tempdir().expect("temporary directory");
	let config = crate::support::write_config(
		directory.path(),
		"127.0.0.1:1".parse().unwrap(),
		crate::support::free_address(),
	);
	let text = std::fs::read_to_string(&config).expect("read configuration");
	let without_key = text
		.split("[request_state]")
		.next()
		.expect("the sections before");
	std::fs::write(&config, without_key).expect("write configuration");
	let reply = retried_at_another_process(&config);
	assert_eq!(reply["result"]["resultType"], "input_required", "{reply}");
}
