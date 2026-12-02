//! Coordinate files for `convert_file`: a CSV or `GeoJSON` file from an allowed directory, read as
//! points.
//!
//! [`FileAccess`] is the seam the tools use; [`fs::FsFileAccess`] implements it on the file system.
//! The parsers in [`csv`](self::csv) and [`geojson`](self::geojson) are pure functions from text to
//! points, each with its [`PointLocation`], and [`parse`] chooses one by the file's extension and
//! checks the point count.

pub mod csv;
pub mod fs;
pub mod geojson;

use std::{
	ffi::OsStr,
	fmt,
	path::{Path, PathBuf},
};

use async_trait::async_trait;
use location_client::conversions::SourcePoints;

/// Reads coordinate files from the allowed directories.
#[cfg_attr(feature = "mocks", mockall::automock)]
#[async_trait]
pub trait FileAccess: Send + Sync {
	/// The points of the file at `path`, relative to the working directory or absolute: a regular
	/// file inside an allowed directory, within the size and point limits, in a supported format.
	/// `client_roots`, the roots a legacy client declared, are allowed for this read too; those
	/// that do not exist are left out.
	///
	/// # Errors
	/// See [`FileError`].
	async fn read_points(
		&self,
		path: &str,
		client_roots: &[PathBuf],
	) -> Result<FilePoints, FileError>;

	/// The server's working directory, canonical, which relative paths are taken from.
	fn working_dir(&self) -> PathBuf;

	/// The regular files in the allowed directories and in their subdirectories down to `depth`
	/// levels, as canonical paths in order; `depth` 0 lists a directory's own files only. Links are
	/// not followed.
	async fn candidates(&self, depth: usize) -> Vec<PathBuf>;
}

/// The points of a coordinate file, and where each sits in it.
#[derive(Debug, Clone, PartialEq)]
pub struct FilePoints {
	pub points: SourcePoints,
	/// Where each point sits in the file, in the order of `points`.
	pub locations: Vec<PointLocation>,
}

/// Where a point sits in its file, in the words the errors use: `line 7` of a CSV file, `feature 3`
/// of a `GeoJSON` file, and `feature 3, point 1` within a `MultiPoint`. Lines count from 1, as an
/// editor shows them; features and the points of a `MultiPoint` count from 0, as their arrays do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointLocation {
	Line(usize),
	Feature(usize),
	MultiPoint { feature: usize, point: usize },
}

impl fmt::Display for PointLocation {
	fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Line(line) => write!(formatter, "line {line}"),
			Self::Feature(feature) => write!(formatter, "feature {feature}"),
			Self::MultiPoint { feature, point } => {
				write!(formatter, "feature {feature}, point {point}")
			}
		}
	}
}

/// Why a file cannot be converted, as the text that follows the `path` argument in a failed call.
///
/// No text echoes how a path resolved or anything else of the file system: a path outside the
/// allowed directories is answered with those directories only.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FileError {
	#[error("the file was not found.")]
	NotFound,
	#[error("not a regular file.")]
	NotAFile,
	#[error("outside the allowed directories: {}.", quoted(.roots))]
	OutsideRoots {
		/// The allowed directories, canonical.
		roots: Vec<PathBuf>,
	},
	#[error("the file cannot be read.")]
	Unreadable,
	#[error("the file is larger than `max_bytes`, {max_bytes} bytes.")]
	TooLarge { max_bytes: u64 },
	#[error("the file is not UTF-8 text.")]
	NotText,
	#[error("the file must end in `.csv`, `.geojson` or `.json`.")]
	UnsupportedExtension,
	/// The content is not a file of points; the text names the line or the feature.
	#[error("{0}")]
	Invalid(String),
	#[error("the file holds no points.")]
	NoPoints,
	#[error("the file holds more than `max_points`, {max_points} points.")]
	TooManyPoints { max_points: usize },
}

/// The points of a file's text, read by the extension of `path` regardless of case: CSV for
/// `.csv`, `GeoJSON` for `.geojson` and `.json`. A leading byte order mark is skipped.
///
/// # Errors
/// [`FileError::UnsupportedExtension`] for any other extension, [`FileError::Invalid`] for text
/// the parser rejects, [`FileError::NoPoints`] for a file without points and
/// [`FileError::TooManyPoints`] for more than `max_points`.
pub fn parse(path: &Path, text: &str, max_points: usize) -> Result<FilePoints, FileError> {
	let text = text.strip_prefix('\u{feff}').unwrap_or(text);
	let extension = path
		.extension()
		.and_then(OsStr::to_str)
		.map(str::to_ascii_lowercase);
	let file = match extension.as_deref() {
		Some("csv") => csv::parse(text)?,
		Some("geojson" | "json") => geojson::parse(text)?,
		_ => return Err(FileError::UnsupportedExtension),
	};
	if file.points.is_empty() {
		return Err(FileError::NoPoints);
	}
	if file.points.len() > max_points {
		return Err(FileError::TooManyPoints { max_points });
	}
	Ok(file)
}

fn quoted(roots: &[PathBuf]) -> String {
	roots
		.iter()
		.map(|root| format!("`{}`", root.display()))
		.collect::<Vec<_>>()
		.join(", ")
}
