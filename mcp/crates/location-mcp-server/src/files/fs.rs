//! [`FileAccess`] on the file system, within the configured directories and limits.

use std::{
	fs::File,
	io::{self, Read},
	path::{Component, Path, PathBuf},
	sync::Arc,
};

use async_trait::async_trait;

use super::{FileAccess, FileError, FilePoints, parse};

/// Reads coordinate files below allowed directories: `[files] roots`, and for a read on behalf of a
/// legacy client its roots, canonicalized at the read.
///
/// A path is made absolute against the working directory and canonicalized with every link
/// resolved, and only a regular file below a root is read, so neither `..` segments nor links lead
/// out of the roots. The size is checked before the file is opened and the read stops after
/// `max_bytes`; the point count is checked after parsing.
#[derive(Debug, Clone)]
pub struct FsFileAccess {
	roots: Arc<[PathBuf]>,
	max_bytes: u64,
	max_points: usize,
	working_dir: PathBuf,
}

impl FsFileAccess {
	/// `roots` are canonical directories, as the configuration yields them. The working directory is
	/// resolved here, once.
	///
	/// # Errors
	/// When the working directory cannot be resolved.
	pub fn new(roots: Vec<PathBuf>, max_bytes: u64, max_points: usize) -> io::Result<Self> {
		Ok(Self {
			roots: roots.into(),
			max_bytes,
			max_points,
			working_dir: dunce::canonicalize(".")?,
		})
	}

	fn read(&self, path: &str, roots: &[PathBuf]) -> Result<FilePoints, FileError> {
		let file = locate(path, roots)?;
		let size = file.metadata().map_err(|_| FileError::Unreadable)?.len();
		if size > self.max_bytes {
			return Err(FileError::TooLarge {
				max_bytes: self.max_bytes,
			});
		}
		let mut bytes = Vec::new();
		File::open(&file)
			.and_then(|opened| opened.take(self.max_bytes + 1).read_to_end(&mut bytes))
			.map_err(|_| FileError::Unreadable)?;
		// The file may have grown since its size was read.
		if bytes.len() as u64 > self.max_bytes {
			return Err(FileError::TooLarge {
				max_bytes: self.max_bytes,
			});
		}
		let text = String::from_utf8(bytes).map_err(|_| FileError::NotText)?;
		parse(&file, &text, self.max_points)
	}
}

#[async_trait]
impl FileAccess for FsFileAccess {
	async fn read_points(
		&self,
		path: &str,
		client_roots: &[PathBuf],
	) -> Result<FilePoints, FileError> {
		let (access, path, client_roots) = (self.clone(), path.to_owned(), client_roots.to_vec());
		tokio::task::spawn_blocking(move || {
			let mut roots = access.roots.to_vec();
			for root in client_roots {
				if let Ok(root) = dunce::canonicalize(root)
					&& !roots.contains(&root)
				{
					roots.push(root);
				}
			}
			access.read(&path, &roots)
		})
		.await
		.map_err(|_| FileError::Unreadable)?
	}

	fn working_dir(&self) -> PathBuf {
		self.working_dir.clone()
	}

	async fn candidates(&self, depth: usize) -> Vec<PathBuf> {
		let roots = Arc::clone(&self.roots);
		tokio::task::spawn_blocking(move || {
			let mut files = Vec::new();
			for root in roots.iter() {
				collect_files(root, depth, &mut files);
			}
			files.sort();
			files.dedup();
			files
		})
		.await
		.unwrap_or_default()
	}
}

/// The canonical path of the regular file at `path` when it lies below one of `roots`.
///
/// A path that does not exist is not found when it would lie below a root, and outside the roots
/// otherwise, so that the answer tells nothing about other directories.
fn locate(path: &str, roots: &[PathBuf]) -> Result<PathBuf, FileError> {
	let outside = || FileError::OutsideRoots {
		roots: roots.to_vec(),
	};
	let absolute = std::path::absolute(path).map_err(|_| FileError::NotFound)?;
	let Ok(canonical) = dunce::canonicalize(&absolute) else {
		return match resolve_missing(&absolute) {
			Some(resolved) if is_below(&resolved, roots) => Err(FileError::NotFound),
			_ => Err(outside()),
		};
	};
	if !is_below(&canonical, roots) {
		return Err(outside());
	}
	if !canonical.is_file() {
		return Err(FileError::NotAFile);
	}
	Ok(canonical)
}

/// Compares whole components, so `/data/samples-old` is not below `/data/samples`.
fn is_below(path: &Path, roots: &[PathBuf]) -> bool {
	roots.iter().any(|root| path.starts_with(root))
}

/// Where a path that does not exist would be: its longest existing prefix canonicalized, followed
/// by the rest with `.` and `..` applied by name.
fn resolve_missing(absolute: &Path) -> Option<PathBuf> {
	let components: Vec<Component<'_>> = absolute.components().collect();
	(1..components.len()).rev().find_map(|split| {
		let prefix: PathBuf = components[..split].iter().collect();
		let mut resolved = dunce::canonicalize(prefix).ok()?;
		for component in &components[split..] {
			match component {
				Component::ParentDir => {
					resolved.pop();
				}
				Component::Normal(name) => resolved.push(name),
				Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
			}
		}
		Some(resolved)
	})
}

/// Adds the regular files of `directory` and of its subdirectories down to `depth` levels, without
/// following links; unreadable entries are skipped.
fn collect_files(directory: &Path, depth: usize, files: &mut Vec<PathBuf>) {
	let Ok(entries) = std::fs::read_dir(directory) else {
		return;
	};
	for entry in entries.flatten() {
		let Ok(kind) = entry.file_type() else {
			continue;
		};
		if kind.is_file() {
			files.push(entry.path());
		} else if kind.is_dir() && depth > 0 {
			collect_files(&entry.path(), depth - 1, files);
		}
	}
}
