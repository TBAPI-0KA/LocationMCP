use std::path::{Path, PathBuf};

use location_client::{
	error::ServiceError,
	places::{Place, PlaceList},
	service::MockLocationService,
};
use location_mcp_server::{
	files::MockFileAccess,
	prompts::completion::{PATH_SEARCH_DEPTH, complete, paths},
	tools::errors::SERVICE_UNAVAILABLE,
};
use rmcp::model::{ArgumentInfo, CompleteResult, ErrorCode};

const WORKING_DIR: &str = if cfg!(windows) { "C:\\work" } else { "/work" };
const OTHER_DIR: &str = if cfg!(windows) { "D:\\data" } else { "/data" };

fn place(index: usize, name: &str) -> Place {
	Place {
		id: format!("0197f3a2-6c1e-7b52-9d4a-{index:012x}"),
		name: name.to_owned(),
		description: None,
		latitude: 0.0,
		longitude: 0.0,
		height: 0.0,
		tags: Vec::new(),
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:53.589Z".to_owned(),
	}
}

fn in_working_dir(relative: &str) -> PathBuf {
	Path::new(WORKING_DIR).join(relative)
}

/// Completes `argument` of `prompt` with `typed`.
async fn run(
	service: &MockLocationService,
	files: &MockFileAccess,
	prompt: &str,
	argument: &str,
	typed: &str,
) -> CompleteResult {
	complete(service, files, prompt, &ArgumentInfo::new(argument, typed))
		.await
		.expect("a completion")
}

/// The values of a completion that needs neither the service nor the files: the mocks have no
/// expectations.
async fn values(prompt: &str, argument: &str, typed: &str) -> Vec<String> {
	run(
		&MockLocationService::new(),
		&MockFileAccess::new(),
		prompt,
		argument,
		typed,
	)
	.await
	.completion
	.values
}

#[tokio::test]
async fn the_frames_complete_by_prefix() {
	assert_eq!(
		values("convert-file", "to", "").await,
		["llh", "ecef", "enu"]
	);
	assert_eq!(values("convert-file", "to", "e").await, ["ecef", "enu"]);
	assert_eq!(values("convert-file", "to", "en").await, ["enu"]);
	assert_eq!(
		values("convert-file", "to", "x").await,
		Vec::<String>::new()
	);
}

#[tokio::test]
async fn the_radius_suggestions_complete_by_prefix() {
	assert_eq!(
		values("explore-place", "radius", "").await,
		["1000", "5000", "10000", "50000"]
	);
	assert_eq!(
		values("explore-place", "radius", "5").await,
		["5000", "50000"]
	);
	assert_eq!(
		values("explore-place", "radius", "10").await,
		["1000", "10000"]
	);
	assert_eq!(
		values("explore-place", "radius", "100").await,
		["1000", "10000"]
	);
	assert_eq!(values("explore-place", "radius", "10000").await, ["10000"]);
}

#[tokio::test]
async fn place_ids_complete_for_each_place_argument() {
	let mut service = MockLocationService::new();
	service.expect_list_places().returning(|_, _| {
		Ok(PlaceList {
			items: vec![place(1, "Louvre"), place(2, "Big Ben")],
			next_cursor: None,
		})
	});
	let files = MockFileAccess::new();
	for (prompt, argument) in [
		("explore-place", "place"),
		("compare-places", "from"),
		("compare-places", "to"),
	] {
		let result = run(&service, &files, prompt, argument, "lou").await;
		assert_eq!(
			result.completion.values,
			[place(1, "").id],
			"{prompt} {argument}"
		);
	}
}

#[tokio::test]
async fn place_ids_complete_over_the_first_thousand_places() {
	let mut service = MockLocationService::new();
	service.expect_list_places().returning(|_, cursor| {
		let page = cursor.map_or(0, |cursor| cursor.parse::<usize>().expect("a page number"));
		Ok(PlaceList {
			items: (0..100)
				.map(|index| place(page * 100 + index, &format!("Place {}", page * 100 + index)))
				.collect(),
			next_cursor: Some((page + 1).to_string()),
		})
	});
	let result = run(
		&service,
		&MockFileAccess::new(),
		"explore-place",
		"place",
		"place",
	)
	.await;
	assert_eq!(result.completion.values.len(), 100);
	assert_eq!(result.completion.total, Some(1_000));
	assert_eq!(result.completion.has_more, Some(true));
}

#[tokio::test]
async fn a_failing_service_fails_the_place_completion_with_a_fixed_sentence() {
	let mut service = MockLocationService::new();
	service
		.expect_list_places()
		.returning(|_, _| Err(ServiceError::Unavailable));
	let error = complete(
		&service,
		&MockFileAccess::new(),
		"compare-places",
		&ArgumentInfo::new("from", "lou"),
	)
	.await
	.expect_err("the service is down");
	assert_eq!(error.code, ErrorCode::INTERNAL_ERROR);
	assert_eq!(error.message, SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn any_other_prompt_or_argument_completes_to_nothing() {
	for (prompt, argument) in [
		("convert-file", "from"),
		("explore-place", "to"),
		("compare-places", "place"),
		("compare-places", "radius"),
		("unknown", "to"),
	] {
		assert!(
			values(prompt, argument, "").await.is_empty(),
			"{prompt} {argument}"
		);
	}
}

#[tokio::test]
async fn the_path_is_completed_from_the_candidates_to_the_depth_of_three() {
	let mut files = MockFileAccess::new();
	files
		.expect_working_dir()
		.return_const(PathBuf::from(WORKING_DIR));
	files
		.expect_candidates()
		.withf(|depth| *depth == 3)
		.times(1)
		.returning(|_| vec![in_working_dir("samples/capitals.csv")]);
	let result = run(
		&MockLocationService::new(),
		&files,
		"convert-file",
		"path",
		"samples/",
	)
	.await;
	assert_eq!(PATH_SEARCH_DEPTH, 3);
	assert_eq!(result.completion.values, ["samples/capitals.csv"]);
}

#[test]
fn a_file_under_the_working_directory_is_relative_and_any_other_is_absolute() {
	let outside = Path::new(OTHER_DIR).join("route.geojson");
	let candidates = [in_working_dir("samples/capitals.csv"), outside.clone()];
	let mut expected = vec![
		"samples/capitals.csv".to_owned(),
		outside.display().to_string(),
	];
	expected.sort();
	let completion = paths(&candidates, Path::new(WORKING_DIR), "");
	assert_eq!(completion.values, expected);
}

#[test]
fn only_coordinate_files_are_offered_whatever_the_case_of_the_extension() {
	let candidates = [
		in_working_dir("a.csv"),
		in_working_dir("b.GeoJSON"),
		in_working_dir("c.json"),
		in_working_dir("notes.txt"),
		in_working_dir("d.csv.bak"),
		in_working_dir("noextension"),
	];
	let completion = paths(&candidates, Path::new(WORKING_DIR), "");
	assert_eq!(completion.values, ["a.csv", "b.GeoJSON", "c.json"]);
}

#[test]
fn paths_are_filtered_by_prefix_and_sorted() {
	let candidates = [
		in_working_dir("samples/b.csv"),
		in_working_dir("samples/a.csv"),
		in_working_dir("other/c.csv"),
		in_working_dir("samples/nested/d.json"),
	];
	let completion = paths(&candidates, Path::new(WORKING_DIR), "samples/");
	assert_eq!(
		completion.values,
		["samples/a.csv", "samples/b.csv", "samples/nested/d.json"]
	);
	assert_eq!(completion.total, None);
}

#[test]
fn more_than_a_hundred_paths_are_cut_with_a_total() {
	let candidates: Vec<PathBuf> = (0..150)
		.map(|index| in_working_dir(&format!("data/file{index:03}.csv")))
		.collect();
	let completion = paths(&candidates, Path::new(WORKING_DIR), "data/");
	assert_eq!(completion.values.len(), 100);
	assert_eq!(completion.values[0], "data/file000.csv");
	assert_eq!(completion.values[99], "data/file099.csv");
	assert_eq!(completion.total, Some(150));
	assert_eq!(completion.has_more, Some(true));
}
