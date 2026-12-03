use std::{
	env::consts::EXE_SUFFIX,
	path::{Path, PathBuf},
};

use location_demo::config::{Config, ConfigError};

const VALID: &str = r#"
[http]
url = "http://127.0.0.1:43261/mcp"

[stdio]
binary = "../deploy/location-mcp"
config = "../deploy/location-mcp.local.toml"

[roots]
directories = [".."]
"#;

fn parse(text: &str) -> Result<Config, ConfigError> {
	Config::parse(text, Path::new("config/location-demo.local.toml"))
}

#[test]
fn parses_a_valid_file() {
	let config = parse(VALID).expect("valid configuration");
	assert_eq!(config.http.url.as_str(), "http://127.0.0.1:43261/mcp");
}

#[test]
fn relative_paths_resolve_against_the_files_directory() {
	let config = parse(VALID).expect("valid configuration");
	let directory = Path::new("config");
	assert_eq!(
		config.stdio.config,
		directory.join("../deploy/location-mcp.local.toml")
	);
	assert_eq!(config.roots.directories, [directory.join("..")]);
}

#[test]
fn a_binary_without_an_extension_takes_the_executable_suffix() {
	let config = parse(VALID).expect("valid configuration");
	assert_eq!(
		config.stdio.binary,
		PathBuf::from(format!("config/../deploy/location-mcp{EXE_SUFFIX}"))
	);
}

#[test]
fn a_binary_with_an_extension_keeps_it() {
	let text = VALID.replace("location-mcp\"", "location-mcp.exe\"");
	let config = parse(&text).expect("valid configuration");
	assert_eq!(
		config.stdio.binary,
		Path::new("config/../deploy/location-mcp.exe")
	);
}

#[test]
fn an_absolute_path_stays_as_it_is() {
	let absolute = std::env::temp_dir().join("location-mcp.exe");
	let text = VALID.replace(
		"\"../deploy/location-mcp\"",
		&format!("'{}'", absolute.display()),
	);
	let config = parse(&text).expect("valid configuration");
	assert_eq!(config.stdio.binary, absolute);
}

#[test]
fn rejects_an_unknown_key_naming_it() {
	let text = VALID.replace("[roots]", "[roots]\nwatch = true");
	let message = parse(&text).unwrap_err().to_string();
	assert!(message.contains("watch"), "{message}");
	assert!(message.contains("location-demo.local.toml"), "{message}");
}

#[test]
fn rejects_a_missing_key_naming_it() {
	let text = VALID.replace("config = \"../deploy/location-mcp.local.toml\"\n", "");
	let message = parse(&text).unwrap_err().to_string();
	assert!(message.contains("config"), "{message}");
}

#[test]
fn rejects_a_missing_section_naming_it() {
	let text = VALID.split("[roots]").next().unwrap();
	let message = parse(text).unwrap_err().to_string();
	assert!(message.contains("roots"), "{message}");
}

#[test]
fn rejects_a_url_that_is_not_http_naming_the_key() {
	let text = VALID.replace("http://127.0.0.1:43261/mcp", "https://127.0.0.1:43261/mcp");
	let message = parse(&text).unwrap_err().to_string();
	assert!(message.contains("http.url"), "{message}");
}
