//! Configuration: one TOML file named by `--config`, strict about unknown and missing keys.

use std::{
	env::consts::EXE_SUFFIX,
	fs,
	path::{Path, PathBuf},
};

use serde::Deserialize;
use url::Url;

/// Why the configuration could not be used; every message names the file and, where it applies,
/// the key.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
	#[error("cannot read configuration file {}: {source}", path.display())]
	Read {
		path: PathBuf,
		source: std::io::Error,
	},
	#[error("invalid configuration file {}: {source}", path.display())]
	Parse {
		path: PathBuf,
		source: toml::de::Error,
	},
	#[error("invalid configuration file {}: `{key}` {problem}", path.display())]
	Invalid {
		path: PathBuf,
		key: &'static str,
		problem: &'static str,
	},
	#[error("invalid configuration file {}: `roots.directories` names {}, which {problem}", path.display(), directory.display())]
	Root {
		path: PathBuf,
		directory: PathBuf,
		problem: &'static str,
	},
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
	pub http: HttpConfig,
	pub stdio: StdioConfig,
	pub roots: RootsConfig,
}

/// The server reached over Streamable HTTP.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HttpConfig {
	/// The MCP endpoint, such as `http://127.0.0.1:43261/mcp`; plain HTTP only.
	pub url: Url,
}

/// The server the host starts for stdio.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StdioConfig {
	/// The server's executable. A relative path resolves against the configuration file's
	/// directory, and a name without an extension takes the platform's executable suffix.
	pub binary: PathBuf,
	/// The server's configuration file, resolved like `binary`.
	pub config: PathBuf,
}

/// The roots the host declares to 2025-11-25 servers.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RootsConfig {
	/// The directories. A relative one resolves against the configuration file's directory; once
	/// the file is loaded, each is canonical.
	pub directories: Vec<PathBuf>,
}

impl Config {
	/// Reads and validates the file at `path`, and canonicalizes the root directories. The paths
	/// of the configuration are absolute, so that a server started in any working directory finds
	/// its binary and its configuration.
	///
	/// # Errors
	/// When the file cannot be read, does not parse, holds an unknown, missing or unusable key, or
	/// names a root that is not an existing directory.
	pub fn load(path: &Path) -> Result<Self, ConfigError> {
		let read = |source| ConfigError::Read {
			path: path.to_owned(),
			source,
		};
		let text = fs::read_to_string(path).map_err(read)?;
		let mut config = Self::parse(&text, &std::path::absolute(path).map_err(read)?)?;
		config.roots.directories = config
			.roots
			.directories
			.iter()
			.map(|directory| canonical_directory(path, directory))
			.collect::<Result<_, _>>()?;
		Ok(config)
	}

	/// Parses `text`; `path` names the file in errors, and relative paths resolve against its
	/// directory.
	///
	/// # Errors
	/// When the text does not parse, or holds an unknown, missing or unusable key.
	pub fn parse(text: &str, path: &Path) -> Result<Self, ConfigError> {
		let mut config: Self = toml::from_str(text).map_err(|source| ConfigError::Parse {
			path: path.to_owned(),
			source,
		})?;
		// The client speaks plain HTTP only: the server listens on loopback.
		if config.http.url.scheme() != "http" {
			return Err(ConfigError::Invalid {
				path: path.to_owned(),
				key: "http.url",
				problem: "must be an http URL",
			});
		}
		let directory = path.parent().unwrap_or(Path::new(""));
		config.stdio.binary = directory.join(&config.stdio.binary);
		if config.stdio.binary.extension().is_none() {
			config.stdio.binary.as_mut_os_string().push(EXE_SUFFIX);
		}
		config.stdio.config = directory.join(&config.stdio.config);
		for root in &mut config.roots.directories {
			*root = directory.join(&*root);
		}
		Ok(config)
	}
}

/// `directory` with every link resolved, once it is an existing directory, in the usual form on
/// Windows rather than the `\\?\` one; `path` names the configuration file in errors.
fn canonical_directory(path: &Path, directory: &Path) -> Result<PathBuf, ConfigError> {
	let invalid = |problem| ConfigError::Root {
		path: path.to_owned(),
		directory: directory.to_owned(),
		problem,
	};
	let canonical = dunce::canonicalize(directory).map_err(|_| invalid("does not exist"))?;
	if !canonical.is_dir() {
		return Err(invalid("is not a directory"));
	}
	Ok(canonical)
}
