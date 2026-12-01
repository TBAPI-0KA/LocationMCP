//! Completion of the arguments of the prompts: frames, radius suggestions, place ids and the
//! coordinate files under the allowed directories.

use std::{
	ffi::OsStr,
	path::{Component, Path, PathBuf},
};

use location_client::service::LocationService;
use rmcp::{
	ErrorData,
	model::{ArgumentInfo, CompleteResult, CompletionInfo},
};

use super::{COMPARE_PLACES, CONVERT_FILE, EXPLORE_PLACE, FRAMES};
use crate::{
	files::FileAccess,
	resources::{
		completion::{place_ids, scan},
		service_error,
	},
};

/// How many directory levels below the allowed directories a path completion looks.
pub const PATH_SEARCH_DEPTH: usize = 3;
/// The radii `explore-place` suggests, in meters.
pub const RADIUS_SUGGESTIONS: [&str; 4] = ["1000", "5000", "10000", "50000"];
/// The extensions of the files `convert_file` reads.
const FILE_EXTENSIONS: [&str; 3] = ["csv", "geojson", "json"];

/// `completion/complete` for an argument of the prompt `prompt`; no values for any other prompt or
/// argument. Paths are given relative to the working directory of `files`.
///
/// # Errors
/// `-32603` when the service fails while the place ids are matched.
pub async fn complete(
	service: &dyn LocationService,
	files: &dyn FileAccess,
	prompt: &str,
	argument: &ArgumentInfo,
) -> Result<CompleteResult, ErrorData> {
	let typed = argument.value.as_str();
	let completion = match (prompt, argument.name.as_str()) {
		(CONVERT_FILE, "to") => {
			let frames: Vec<String> = FRAMES.iter().map(ToString::to_string).collect();
			with_prefix(frames, typed)
		}
		(CONVERT_FILE, "path") => {
			let candidates = files.candidates(PATH_SEARCH_DEPTH).await;
			paths(&candidates, &files.working_dir(), typed)
		}
		(EXPLORE_PLACE, "radius") => with_prefix(RADIUS_SUGGESTIONS.map(str::to_owned), typed),
		(EXPLORE_PLACE, "place") | (COMPARE_PLACES, "from" | "to") => {
			let places = scan(service).await.map_err(|error| service_error(&error))?;
			place_ids(&places, typed)
		}
		_ => return Ok(CompleteResult::default()),
	};
	Ok(CompleteResult::new(completion))
}

/// The coordinate files among `candidates`, as the paths `convert_file` accepts, that start with
/// `typed`: sorted, at most 100, with `total` and `hasMore` when more match.
///
/// A path is relative to `working_dir`, written with `/`, when the file lies under it, and
/// absolute otherwise.
#[must_use]
pub fn paths(candidates: &[PathBuf], working_dir: &Path, typed: &str) -> CompletionInfo {
	let mut values: Vec<String> = candidates
		.iter()
		.filter(|candidate| is_coordinate_file(candidate))
		.map(|candidate| given_path(candidate, working_dir))
		.collect();
	values.sort();
	with_prefix(values, typed)
}

/// The `values` that start with `typed`, in their order, at most 100, with `total` and `hasMore`
/// when more match.
fn with_prefix(values: impl IntoIterator<Item = String>, typed: &str) -> CompletionInfo {
	let mut matches: Vec<String> = values
		.into_iter()
		.filter(|value| value.starts_with(typed))
		.collect();
	let mut completion = CompletionInfo::default();
	if matches.len() > CompletionInfo::MAX_VALUES {
		completion.total = u32::try_from(matches.len()).ok();
		completion.has_more = Some(true);
		matches.truncate(CompletionInfo::MAX_VALUES);
	}
	completion.values = matches;
	completion
}

fn is_coordinate_file(path: &Path) -> bool {
	path.extension()
		.and_then(OsStr::to_str)
		.is_some_and(|extension| {
			FILE_EXTENSIONS
				.iter()
				.any(|allowed| extension.eq_ignore_ascii_case(allowed))
		})
}

fn given_path(path: &Path, working_dir: &Path) -> String {
	let Ok(relative) = path.strip_prefix(working_dir) else {
		return path.display().to_string();
	};
	relative
		.components()
		.filter_map(|component| match component {
			Component::Normal(name) => Some(name.to_string_lossy()),
			_ => None,
		})
		.collect::<Vec<_>>()
		.join("/")
}
