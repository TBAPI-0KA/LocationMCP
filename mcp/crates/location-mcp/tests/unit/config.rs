use std::{path::Path, time::Duration};

use location_mcp::config::{Config, ConfigError, LogFormat};

const VALID: &str = r#"
[http]
bind = "127.0.0.1:43261"
allowed_hosts = ["localhost", "127.0.0.1"]
allowed_origins = ["http://localhost:6274"]
shutdown_grace_ms = 5000
max_body_bytes = 1048576
receive_timeout_ms = 30000

[log]
filter = "info,rmcp=warn"
format = "json"
"#;

fn parse(text: &str) -> Result<Config, ConfigError> {
	Config::parse(text, Path::new("test.toml"))
}

#[test]
fn parses_a_valid_file() {
	let config = parse(VALID).expect("valid configuration");
	assert_eq!(config.http.bind, "127.0.0.1:43261".parse().unwrap());
	assert_eq!(config.http.allowed_hosts, ["localhost", "127.0.0.1"]);
	assert_eq!(config.http.allowed_origins, ["http://localhost:6274"]);
	assert_eq!(config.http.shutdown_grace(), Duration::from_secs(5));
	assert_eq!(config.http.max_body_bytes, 1_048_576);
	assert_eq!(config.http.receive_timeout(), Duration::from_secs(30));
	assert_eq!(config.log.filter, "info,rmcp=warn");
	assert_eq!(config.log.format, LogFormat::Json);
}

#[test]
fn rejects_an_unknown_key_naming_it() {
	let text = VALID.replace("[log]", "[log]\nlevel = \"debug\"");
	let message = parse(&text).unwrap_err().to_string();
	assert!(message.contains("level"), "{message}");
	assert!(message.contains("test.toml"), "{message}");
}

#[test]
fn rejects_a_missing_key_naming_it() {
	let text = VALID.replace("shutdown_grace_ms = 5000\n", "");
	let message = parse(&text).unwrap_err().to_string();
	assert!(message.contains("shutdown_grace_ms"), "{message}");
}

#[test]
fn rejects_a_missing_section_naming_it() {
	let text = VALID.split("[log]").next().unwrap();
	let message = parse(text).unwrap_err().to_string();
	assert!(message.contains("log"), "{message}");
}

#[test]
fn rejects_an_unknown_log_format() {
	let text = VALID.replace("json", "xml");
	let message = parse(&text).unwrap_err().to_string();
	assert!(message.contains("xml"), "{message}");
}

#[test]
fn rejects_an_empty_host_list_naming_the_key() {
	let text = VALID.replace(r#"["localhost", "127.0.0.1"]"#, "[]");
	let message = parse(&text).unwrap_err().to_string();
	assert!(message.contains("http.allowed_hosts"), "{message}");
}

#[test]
fn rejects_unusable_request_limits_naming_the_key() {
	let cases = [
		(
			"max_body_bytes = 1048576",
			"max_body_bytes = 0",
			"http.max_body_bytes",
		),
		(
			"receive_timeout_ms = 30000",
			"receive_timeout_ms = 0",
			"http.receive_timeout_ms",
		),
	];
	for (valid, unusable, key) in cases {
		let text = VALID.replace(valid, unusable);
		let message = parse(&text).unwrap_err().to_string();
		assert!(message.contains(key), "{message}");
	}
}
