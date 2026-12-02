//! Reading coordinate files from temporary directories and from the repository's samples.

use std::{
	fs,
	path::{Path, PathBuf},
};

use location_client::{
	conversions::SourcePoints,
	coordinates::{Frame, LlhPoint},
};
use location_mcp_server::files::{FileAccess, FileError, fs::FsFileAccess};
use tempfile::TempDir;

const MAX_BYTES: u64 = 1024;
const MAX_POINTS: usize = 3;
const CSV: &str = "latitude,longitude\n48.8584,2.2945\n";

/// A temporary directory holding `root`, the allowed directory, and `outside`, a sibling of it.
struct Tree {
	_directory: TempDir,
	root: PathBuf,
	outside: PathBuf,
}

impl Tree {
	fn new() -> Self {
		// Below the build directory, on the drive of the working directory, so that a relative path
		// can reach it on Windows too.
		let directory =
			tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("temporary directory");
		// Canonical, as the configuration hands roots over: no 8.3 names, no `\\?\` prefix.
		let base = dunce::canonicalize(directory.path()).expect("canonical temporary directory");
		let (root, outside) = (base.join("root"), base.join("outside"));
		fs::create_dir_all(root.join("nested/deeper")).expect("root");
		fs::create_dir_all(&outside).expect("outside");
		Self {
			_directory: directory,
			root,
			outside,
		}
	}

	fn access(&self) -> FsFileAccess {
		FsFileAccess::new(vec![self.root.clone()], MAX_BYTES, MAX_POINTS).expect("file access")
	}
}

/// Writes `text` to `path` and returns the path as a tool argument.
fn write(path: &Path, text: &str) -> String {
	fs::write(path, text).expect("write a file");
	path.to_str().expect("a UTF-8 path").to_owned()
}

fn outside_roots(tree: &Tree) -> FileError {
	FileError::OutsideRoots {
		roots: vec![tree.root.clone()],
	}
}

#[tokio::test]
async fn a_file_inside_the_root_is_read_as_points() {
	let tree = Tree::new();
	let path = write(&tree.root.join("nested/points.csv"), CSV);
	let points = tree.access().read_points(&path, &[]).await;
	assert_eq!(
		points.map(|file| file.points),
		Ok(SourcePoints::Llh(vec![LlhPoint {
			latitude: 48.8584,
			longitude: 2.2945,
			height: 0.0,
		}]))
	);
}

#[tokio::test]
async fn a_relative_path_resolves_against_the_working_directory() {
	let tree = Tree::new();
	write(&tree.root.join("points.csv"), CSV);
	let working_directory = std::env::current_dir().expect("working directory");
	let relative = pathdiff(&tree.root.join("points.csv"), &working_directory);
	let points = tree.access().read_points(&relative, &[]).await;
	assert_eq!(points.map(|file| file.points.len()), Ok(1), "{relative}");
}

#[tokio::test]
async fn dot_dot_segments_out_of_the_root_name_the_allowed_directories() {
	let tree = Tree::new();
	write(&tree.outside.join("secret.csv"), CSV);
	let path = tree
		.root
		.join("nested")
		.join("..")
		.join("..")
		.join("outside")
		.join("secret.csv");
	let error = tree
		.access()
		.read_points(path.to_str().unwrap(), &[])
		.await
		.unwrap_err();
	assert_eq!(error, outside_roots(&tree));
	let text = error.to_string();
	assert!(text.contains(&tree.root.display().to_string()), "{text}");
	assert!(!text.contains("secret"), "{text}");
}

#[tokio::test]
async fn a_symbolic_link_out_of_the_root_names_the_allowed_directories() {
	let tree = Tree::new();
	let target = tree.outside.join("secret.csv");
	write(&target, CSV);
	let link = tree.root.join("link.csv");
	#[cfg(windows)]
	let created = std::os::windows::fs::symlink_file(&target, &link);
	#[cfg(unix)]
	let created = std::os::unix::fs::symlink(&target, &link);
	if let Err(error) = created {
		// Windows creates symbolic links only with Developer Mode or elevation.
		eprintln!("skipped: cannot create a symbolic link here: {error}");
		return;
	}
	let error = tree
		.access()
		.read_points(link.to_str().unwrap(), &[])
		.await
		.unwrap_err();
	assert_eq!(error, outside_roots(&tree));
}

/// Windows creates a directory junction without a privilege, so a link out of a root is covered
/// there even where the symbolic link test skips.
#[cfg(windows)]
#[tokio::test]
async fn a_junction_out_of_the_root_names_the_allowed_directories() {
	let tree = Tree::new();
	write(&tree.outside.join("secret.csv"), CSV);
	let junction = tree.root.join("escape");
	if let Err(error) = crate::support::link_directory(&tree.outside, &junction) {
		eprintln!("skipped: cannot create a junction here: {error}");
		return;
	}
	// An existing file through the junction, and a missing one, which resolves through it too.
	for path in [junction.join("secret.csv"), junction.join("missing.csv")] {
		let error = tree
			.access()
			.read_points(path.to_str().unwrap(), &[])
			.await
			.unwrap_err();
		assert_eq!(error, outside_roots(&tree), "{}", path.display());
	}
}

#[tokio::test]
async fn a_directory_is_not_a_regular_file() {
	let tree = Tree::new();
	let directory = tree.root.join("nested");
	let error = tree
		.access()
		.read_points(directory.to_str().unwrap(), &[])
		.await
		.unwrap_err();
	assert_eq!(error, FileError::NotAFile);
}

#[tokio::test]
async fn a_missing_file_inside_the_root_is_not_found() {
	let tree = Tree::new();
	let path = tree.root.join("nested/missing.csv");
	let error = tree
		.access()
		.read_points(path.to_str().unwrap(), &[])
		.await
		.unwrap_err();
	assert_eq!(error, FileError::NotFound);
}

#[tokio::test]
async fn a_missing_file_outside_the_root_tells_nothing_of_its_directory() {
	let tree = Tree::new();
	for path in [
		tree.outside.join("missing.csv"),
		tree.root.join("..").join("outside").join("missing.csv"),
		tree.root
			.join("nope")
			.join("..")
			.join("..")
			.join("missing.csv"),
	] {
		let error = tree
			.access()
			.read_points(path.to_str().unwrap(), &[])
			.await
			.unwrap_err();
		assert_eq!(error, outside_roots(&tree), "{}", path.display());
	}
}

#[tokio::test]
async fn a_file_over_max_bytes_is_refused() {
	let tree = Tree::new();
	let big = format!("latitude,longitude\n{}", "48.8584,2.2945\n".repeat(80));
	assert!(big.len() as u64 > MAX_BYTES);
	let path = write(&tree.root.join("big.csv"), &big);
	let error = tree.access().read_points(&path, &[]).await.unwrap_err();
	assert_eq!(
		error,
		FileError::TooLarge {
			max_bytes: MAX_BYTES
		}
	);
}

#[tokio::test]
async fn a_file_over_max_points_is_refused() {
	let tree = Tree::new();
	let text = format!("latitude,longitude\n{}", "1,2\n".repeat(MAX_POINTS + 1));
	let path = write(&tree.root.join("many.csv"), &text);
	let error = tree.access().read_points(&path, &[]).await.unwrap_err();
	assert_eq!(
		error,
		FileError::TooManyPoints {
			max_points: MAX_POINTS
		}
	);
}

#[tokio::test]
async fn a_file_that_is_not_utf8_is_refused() {
	let tree = Tree::new();
	let path = tree.root.join("binary.csv");
	fs::write(&path, [0xff, 0xfe, 0x00, 0x01]).expect("write a file");
	let error = tree
		.access()
		.read_points(path.to_str().unwrap(), &[])
		.await
		.unwrap_err();
	assert_eq!(error, FileError::NotText);
}

#[tokio::test]
async fn candidates_are_the_regular_files_down_to_the_depth() {
	let tree = Tree::new();
	write(&tree.root.join("a.csv"), CSV);
	write(&tree.root.join("nested/b.geojson"), "{}");
	write(&tree.root.join("nested/deeper/c.csv"), CSV);
	write(&tree.outside.join("d.csv"), CSV);
	let access = tree.access();
	assert_eq!(access.candidates(0).await, [tree.root.join("a.csv")]);
	assert_eq!(
		access.candidates(1).await,
		[tree.root.join("a.csv"), tree.root.join("nested/b.geojson")]
	);
	assert_eq!(access.candidates(2).await.len(), 3);
}

/// The repository's samples, through the shipped limits.
fn samples() -> FsFileAccess {
	let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../samples");
	let root = dunce::canonicalize(root).expect("the repository's samples");
	FsFileAccess::new(vec![root.clone()], 4_194_304, 10_000).expect("file access")
}

fn sample(name: &str) -> String {
	let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../samples");
	dunce::canonicalize(root.join(name))
		.expect("a sample")
		.to_str()
		.expect("a UTF-8 path")
		.to_owned()
}

#[tokio::test]
async fn every_sample_reads_with_its_frame_and_point_count() {
	let access = samples();
	for (name, frame, count) in [
		("capitals.csv", Frame::Llh, 40),
		("capitals-ecef.csv", Frame::Ecef, 40),
		("landmarks.geojson", Frame::Llh, 12),
		("grid-1000.csv", Frame::Llh, 1000),
	] {
		let points = access
			.read_points(&sample(name), &[])
			.await
			.expect(name)
			.points;
		assert_eq!((points.frame(), points.len()), (frame, count), "{name}");
	}
}

/// `path` relative to `base`, both absolute, with `..` where `path` leaves `base`.
fn pathdiff(path: &Path, base: &Path) -> String {
	let (path, base): (Vec<_>, Vec<_>) = (path.components().collect(), base.components().collect());
	let common = path.iter().zip(&base).take_while(|(a, b)| a == b).count();
	let mut relative = PathBuf::new();
	for _ in common..base.len() {
		relative.push("..");
	}
	for component in &path[common..] {
		relative.push(component);
	}
	relative.to_str().expect("a UTF-8 path").to_owned()
}

#[test]
fn the_working_directory_is_the_canonical_current_directory() {
	let access = samples();
	assert_eq!(
		access.working_dir(),
		dunce::canonicalize(".").expect("a working directory")
	);
}
