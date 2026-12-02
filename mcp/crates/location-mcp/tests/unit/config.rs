use std::{
	path::{Path, PathBuf},
	time::Duration,
};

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

[service]
url = "http://127.0.0.1:43260"
request_timeout_ms = 10000

[files]
roots = ["../samples", "/srv/coordinates"]
max_bytes = 4194304
max_points = 10000

[tasks]
poll_interval_ms = 1000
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
	assert_eq!(config.service.url.as_str(), "http://127.0.0.1:43260/");
	assert_eq!(config.service.request_timeout(), Duration::from_secs(10));
	assert_eq!(config.files.max_bytes, 4_194_304);
	assert_eq!(config.files.max_points, 10_000);
	assert_eq!(config.tasks.poll_interval(), Duration::from_secs(1));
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
fn rejects_a_missing_service_section_naming_it() {
	let text = VALID.split("[service]").next().unwrap();
	let message = parse(text).unwrap_err().to_string();
	assert!(message.contains("service"), "{message}");
}

#[test]
fn rejects_an_unknown_service_key_naming_it() {
	let text = VALID.replace("[service]", "[service]\nretries = 3");
	let message = parse(&text).unwrap_err().to_string();
	assert!(message.contains("retries"), "{message}");
}

#[test]
fn rejects_a_service_url_that_is_not_http_naming_the_key() {
	for url in ["https://127.0.0.1:43260", "ftp://127.0.0.1:43260"] {
		let text = VALID.replace("http://127.0.0.1:43260", url);
		let message = parse(&text).unwrap_err().to_string();
		assert!(message.contains("service.url"), "{message}");
	}
}

#[test]
fn rejects_a_service_url_that_does_not_parse_naming_the_key() {
	let text = VALID.replace("http://127.0.0.1:43260", "127.0.0.1 port 43260");
	let message = parse(&text).unwrap_err().to_string();
	assert!(message.contains("url"), "{message}");
}

#[test]
fn rejects_a_zero_service_timeout_naming_the_key() {
	let text = VALID.replace("request_timeout_ms = 10000", "request_timeout_ms = 0");
	let message = parse(&text).unwrap_err().to_string();
	assert!(message.contains("service.request_timeout_ms"), "{message}");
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

#[test]
fn relative_roots_resolve_against_the_files_directory() {
	let config = Config::parse(VALID, Path::new("config/location-mcp.local.toml"))
		.expect("valid configuration");
	assert_eq!(
		config.files.roots,
		[
			Path::new("config").join("../samples"),
			PathBuf::from("/srv/coordinates"),
		]
	);
}

#[test]
fn a_file_without_a_directory_keeps_its_roots_relative_to_the_working_directory() {
	let config = parse(VALID).expect("valid configuration");
	assert_eq!(config.files.roots[0], Path::new("../samples"));
}

#[test]
fn rejects_a_missing_files_or_tasks_section_naming_it() {
	for (section, next) in [("[files]", "[tasks]"), ("[tasks]", "")] {
		let start = VALID.find(section).unwrap();
		let end = if next.is_empty() {
			VALID.len()
		} else {
			VALID.find(next).unwrap()
		};
		let text = format!("{}{}", &VALID[..start], &VALID[end..]);
		let message = parse(&text).unwrap_err().to_string();
		assert!(
			message.contains(&section[1..section.len() - 1]),
			"{message}"
		);
	}
}

#[test]
fn rejects_unusable_batch_settings_naming_the_key() {
	let cases = [
		(
			r#"roots = ["../samples", "/srv/coordinates"]"#,
			"roots = []",
			"files.roots",
		),
		("max_bytes = 4194304", "max_bytes = 0", "files.max_bytes"),
		("max_points = 10000", "max_points = 0", "files.max_points"),
		(
			"poll_interval_ms = 1000",
			"poll_interval_ms = 249",
			"tasks.poll_interval_ms",
		),
	];
	for (valid, invalid, key) in cases {
		let message = parse(&VALID.replace(valid, invalid))
			.unwrap_err()
			.to_string();
		assert!(message.contains(key), "{message}");
	}
}

#[test]
fn accepts_the_shortest_poll_interval() {
	let text = VALID.replace("poll_interval_ms = 1000", "poll_interval_ms = 250");
	let config = parse(&text).expect("valid configuration");
	assert_eq!(config.tasks.poll_interval(), Duration::from_millis(250));
}

/// 32 bytes of 7, as base64.
const KEY: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=";

fn with_request_state(section: &str) -> String {
	format!("{VALID}\n[request_state]\n{section}\n")
}

#[test]
fn without_a_request_state_section_each_process_makes_its_own_key() {
	let config = parse(VALID).expect("valid configuration");
	assert!(config.request_state.is_none());
}

#[test]
fn a_request_state_key_is_base64_of_at_least_32_bytes() {
	let config =
		parse(&with_request_state(&format!("key = \"{KEY}\""))).expect("valid configuration");
	let section = config.request_state.expect("the section");
	assert_eq!(section.key_bytes(), Ok(vec![7; 32]));
}

#[test]
fn rejects_a_request_state_key_that_is_not_base64_or_too_short_naming_it_and_not_its_value() {
	let short = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcH"; // 30 bytes
	for (key, problem) in [
		("not base64!", "base64"),
		(short, "at least 32 bytes"),
		("", "at least 32 bytes"),
	] {
		let message = parse(&with_request_state(&format!("key = \"{key}\"")))
			.unwrap_err()
			.to_string();
		assert!(message.contains("request_state.key"), "{message}");
		assert!(message.contains(problem), "{message}");
		assert!(key.is_empty() || !message.contains(key), "{message}");
	}
}

#[test]
fn rejects_an_unknown_request_state_key_naming_it() {
	let text = with_request_state(&format!("key = \"{KEY}\"\nrotate = true"));
	let message = parse(&text).unwrap_err().to_string();
	assert!(message.contains("rotate"), "{message}");
}

#[test]
fn rejects_a_request_state_section_without_its_key() {
	let message = parse(&with_request_state("")).unwrap_err().to_string();
	assert!(message.contains("key"), "{message}");
}
