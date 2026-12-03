//! Loading configuration files: the shipped one, and copies of it with other roots in temporary
//! directories.

use std::{
	env::consts::EXE_SUFFIX,
	fs,
	path::{Path, PathBuf},
};

use location_demo::config::Config;

fn repository() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn shipped() -> PathBuf {
	repository().join("config/location-demo.local.toml")
}

/// A copy of the shipped configuration in `directory`, with `roots`, a TOML array, as its roots.
fn config_with_roots(directory: &Path, roots: &str) -> PathBuf {
	let text = fs::read_to_string(shipped()).expect("the shipped configuration");
	let path = directory.join("location-demo.toml");
	fs::write(
		&path,
		text.replace(r#"directories = [".."]"#, &format!("directories = {roots}")),
	)
	.expect("write configuration");
	path
}

#[test]
fn the_shipped_configuration_names_the_deploy_package_and_the_repository() {
	let config = Config::load(&shipped()).expect("the shipped configuration");
	let directory = std::path::absolute(repository().join("config")).expect("an absolute path");
	assert_eq!(
		config.stdio.binary,
		directory.join(format!("../deploy/location-mcp{EXE_SUFFIX}"))
	);
	assert_eq!(
		config.stdio.config,
		directory.join("../deploy/location-mcp.local.toml")
	);
	let root = dunce::canonicalize(repository()).expect("the repository");
	assert_eq!(config.roots.directories, [root]);
	assert_eq!(config.http.url.as_str(), "http://127.0.0.1:43261/mcp");
}

#[test]
fn a_root_is_canonical_once_loaded() {
	let directory = tempfile::tempdir().expect("temporary directory");
	fs::create_dir(directory.path().join("data")).expect("a directory");
	let path = config_with_roots(directory.path(), r#"["data"]"#);
	let config = Config::load(&path).expect("valid configuration");
	let expected = dunce::canonicalize(directory.path().join("data")).expect("canonical");
	assert_eq!(config.roots.directories, [expected]);
}

#[test]
fn a_missing_root_stops_loading_naming_it() {
	let directory = tempfile::tempdir().expect("temporary directory");
	let path = config_with_roots(directory.path(), r#"["no-such-directory"]"#);
	let message = Config::load(&path).unwrap_err().to_string();
	assert!(message.contains("roots.directories"), "{message}");
	assert!(message.contains("no-such-directory"), "{message}");
	assert!(message.contains("does not exist"), "{message}");
}

#[test]
fn loaded_paths_are_absolute() {
	let directory = tempfile::tempdir().expect("temporary directory");
	let path = config_with_roots(directory.path(), r#"["."]"#);
	let config = Config::load(&path).expect("valid configuration");
	assert!(config.stdio.binary.is_absolute(), "{config:?}");
	assert!(config.stdio.config.is_absolute(), "{config:?}");
}

#[test]
fn names_the_file_it_cannot_read() {
	let message = Config::load(Path::new("no/such/location-demo.toml"))
		.unwrap_err()
		.to_string();
	assert!(message.contains("location-demo.toml"), "{message}");
}
