//! Reading the configuration file from disk.

use std::path::Path;

use location_mcp::config::Config;

#[test]
fn names_the_file_it_cannot_read() {
	let message = Config::load(Path::new("no/such/location-mcp.toml"))
		.unwrap_err()
		.to_string();
	assert!(message.contains("location-mcp.toml"), "{message}");
}
