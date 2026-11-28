//! The `VERSION` file next to the executable.

use std::fs;

use location_mcp::version::read_from;

#[test]
fn reports_the_commit_of_a_version_file() {
	let directory = tempfile::tempdir().expect("temporary directory");
	fs::write(
		directory.path().join("VERSION"),
		"e5fcdb1-dirty 2026-11-30T18:05:00Z\n",
	)
	.expect("write VERSION");
	assert_eq!(read_from(directory.path()), "e5fcdb1-dirty");
}

#[test]
fn reports_dev_without_a_version_file() {
	let directory = tempfile::tempdir().expect("temporary directory");
	assert_eq!(read_from(directory.path()), "dev");
}

#[test]
fn reports_dev_for_an_empty_version_file() {
	let directory = tempfile::tempdir().expect("temporary directory");
	fs::write(directory.path().join("VERSION"), "\n").expect("write VERSION");
	assert_eq!(read_from(directory.path()), "dev");
}
