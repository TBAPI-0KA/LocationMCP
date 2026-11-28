//! The version the server reports: the commit recorded in the `VERSION` file next to the executable.

use std::{fs, path::Path};

const VERSION_FILE: &str = "VERSION";
const DEV_VERSION: &str = "dev";

/// Version of the running executable, `dev` when no `VERSION` file sits next to it.
#[must_use]
pub fn of_running_executable() -> String {
	std::env::current_exe()
		.ok()
		.and_then(|exe| exe.parent().map(Path::to_path_buf))
		.map_or_else(|| DEV_VERSION.to_owned(), |directory| read_from(&directory))
}

/// Commit recorded in `<directory>/VERSION`, `dev` when the file is absent or empty.
///
/// The file holds one line, `<commit> <UTC build time>`; only the commit is the version.
#[must_use]
pub fn read_from(directory: &Path) -> String {
	fs::read_to_string(directory.join(VERSION_FILE))
		.ok()
		.and_then(|text| text.split_whitespace().next().map(str::to_owned))
		.unwrap_or_else(|| DEV_VERSION.to_owned())
}
