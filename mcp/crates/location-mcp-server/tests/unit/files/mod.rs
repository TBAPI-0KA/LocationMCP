mod csv;
mod geojson;

use std::path::{Path, PathBuf};

use location_client::{conversions::SourcePoints, coordinates::LlhPoint};
use location_mcp_server::files::{FileError, parse};

const CSV: &str = "latitude,longitude\n48.8584,2.2945\n51.5007,-0.1246\n";
const GEOJSON: &str = r#"{"type": "Point", "coordinates": [2.2945, 48.8584]}"#;

/// The points of a file, without their locations.
fn points(path: &Path, text: &str, max_points: usize) -> Result<SourcePoints, FileError> {
	parse(path, text, max_points).map(|file| file.points)
}

fn llh(latitude: f64, longitude: f64) -> LlhPoint {
	LlhPoint {
		latitude,
		longitude,
		height: 0.0,
	}
}

#[test]
fn the_extension_chooses_the_parser_regardless_of_case() {
	let two = SourcePoints::Llh(vec![llh(48.8584, 2.2945), llh(51.5007, -0.1246)]);
	assert_eq!(points(Path::new("points.csv"), CSV, 10), Ok(two.clone()));
	assert_eq!(points(Path::new("POINTS.CSV"), CSV, 10), Ok(two));
	let one = SourcePoints::Llh(vec![llh(48.8584, 2.2945)]);
	for name in ["points.geojson", "points.json", "points.GeoJSON"] {
		assert_eq!(
			points(Path::new(name), GEOJSON, 10),
			Ok(one.clone()),
			"{name}"
		);
	}
}

#[test]
fn any_other_extension_names_the_supported_ones() {
	for name in ["points.txt", "points", "points.csv.bak"] {
		let error = parse(Path::new(name), CSV, 10).unwrap_err();
		assert_eq!(error, FileError::UnsupportedExtension, "{name}");
		let text = error.to_string();
		for extension in ["`.csv`", "`.geojson`", "`.json`"] {
			assert!(text.contains(extension), "{text}");
		}
	}
}

#[test]
fn a_byte_order_mark_is_skipped() {
	let text = format!("\u{feff}{CSV}");
	assert_eq!(
		points(Path::new("points.csv"), &text, 10).map(|points| points.len()),
		Ok(2)
	);
}

#[test]
fn a_file_without_points_is_rejected() {
	assert_eq!(
		parse(Path::new("points.csv"), "latitude,longitude\n", 10),
		Err(FileError::NoPoints)
	);
	assert_eq!(
		parse(
			Path::new("points.geojson"),
			r#"{"type": "FeatureCollection", "features": []}"#,
			10
		),
		Err(FileError::NoPoints)
	);
}

#[test]
fn one_point_more_than_the_limit_names_max_points() {
	assert_eq!(
		points(Path::new("points.csv"), CSV, 2).map(|points| points.len()),
		Ok(2)
	);
	let error = parse(Path::new("points.csv"), CSV, 1).unwrap_err();
	assert_eq!(error, FileError::TooManyPoints { max_points: 1 });
	assert!(error.to_string().contains("`max_points`"), "{error}");
}

#[test]
fn a_parse_error_passes_through() {
	assert!(matches!(
		parse(Path::new("points.csv"), "latitude,longitude\n1,north\n", 10),
		Err(FileError::Invalid(text)) if text.contains("line 2")
	));
}

#[test]
fn texts_name_the_problem_and_only_the_allowed_directories() {
	let roots = vec![PathBuf::from("/data/samples"), PathBuf::from("/data/more")];
	assert_eq!(
		FileError::OutsideRoots { roots }.to_string(),
		format!(
			"outside the allowed directories: `{}`, `{}`.",
			Path::new("/data/samples").display(),
			Path::new("/data/more").display()
		)
	);
	assert!(
		FileError::TooLarge { max_bytes: 4096 }
			.to_string()
			.contains("`max_bytes`")
	);
	assert!(FileError::NotFound.to_string().contains("not found"));
	assert!(
		FileError::NotAFile
			.to_string()
			.contains("not a regular file")
	);
}
