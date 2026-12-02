//! Reading the configuration file from disk: the file itself, and the roots of `[files]`.

use std::{fs, path::Path};

use location_mcp::config::Config;

use crate::support::{free_address, write_config};

#[test]
fn names_the_file_it_cannot_read() {
	let message = Config::load(Path::new("no/such/location-mcp.toml"))
		.unwrap_err()
		.to_string();
	assert!(message.contains("location-mcp.toml"), "{message}");
}

/// A configuration file in `directory/config` whose `[files] roots` are `roots`, a TOML array.
fn config_with_roots(directory: &Path, roots: &str) -> std::path::PathBuf {
	let config_directory = directory.join("config");
	fs::create_dir_all(&config_directory).expect("configuration directory");
	let path = write_config(&config_directory, free_address(), free_address());
	let text = fs::read_to_string(&path)
		.expect("read configuration")
		.replace(r#"roots = ["."]"#, &format!("roots = {roots}"));
	fs::write(&path, text).expect("write configuration");
	path
}

#[test]
fn a_relative_root_resolves_against_the_files_directory_and_is_canonical() {
	let directory = tempfile::tempdir().expect("temporary directory");
	fs::create_dir(directory.path().join("samples")).expect("samples");
	let path = config_with_roots(directory.path(), r#"["../samples"]"#);
	let config = Config::load(&path).expect("valid configuration");
	let expected = dunce::canonicalize(directory.path().join("samples")).expect("canonical");
	assert_eq!(config.files.roots, [expected]);
}

#[test]
fn a_root_that_does_not_exist_stops_loading_naming_it() {
	let directory = tempfile::tempdir().expect("temporary directory");
	let path = config_with_roots(directory.path(), r#"["../no-such-samples"]"#);
	let message = Config::load(&path).unwrap_err().to_string();
	assert!(message.contains("files.roots"), "{message}");
	assert!(message.contains("no-such-samples"), "{message}");
	assert!(message.contains("does not exist"), "{message}");
}

#[test]
fn a_root_that_is_a_file_stops_loading() {
	let directory = tempfile::tempdir().expect("temporary directory");
	fs::write(directory.path().join("points.csv"), "x,y,z\n").expect("a file");
	let path = config_with_roots(directory.path(), r#"["../points.csv"]"#);
	let message = Config::load(&path).unwrap_err().to_string();
	assert!(message.contains("is not a directory"), "{message}");
}

#[test]
fn the_shipped_local_configuration_allows_the_repositorys_samples() {
	let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
	let config = Config::load(&repository.join("config/location-mcp.local.toml"))
		.expect("the shipped configuration");
	let samples = dunce::canonicalize(repository.join("samples")).expect("the samples");
	assert_eq!(config.files.roots, [samples]);
}
