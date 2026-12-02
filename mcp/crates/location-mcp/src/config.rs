//! Configuration: one TOML file named by `--config`, strict about unknown and missing keys.

use std::{
	fs,
	net::SocketAddr,
	path::{Path, PathBuf},
	time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use rmcp::model::RequestStateCodec;
use serde::Deserialize;
use url::Url;

/// The shortest `tasks.poll_interval_ms`: Claude Code polls a task no more often.
pub const MIN_POLL_INTERVAL_MS: u64 = 250;

/// Why the configuration could not be used; every message names the file and, where it applies, the key.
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
	#[error("invalid configuration file {}: `files.roots` names {}, which {problem}", path.display(), root.display())]
	Root {
		path: PathBuf,
		root: PathBuf,
		problem: &'static str,
	},
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
	pub http: HttpConfig,
	pub log: LogConfig,
	pub service: ServiceConfig,
	pub files: FilesConfig,
	pub tasks: TasksConfig,
	/// The only optional section: without it, each process seals with a key of its own.
	pub request_state: Option<RequestStateConfig>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HttpConfig {
	/// Address the HTTP transport binds.
	pub bind: SocketAddr,
	/// `Host` values accepted on `/mcp`; an entry without a port matches any port.
	pub allowed_hosts: Vec<String>,
	/// `Origin` values accepted on `/mcp`, with explicit ports; an empty list refuses every `Origin`.
	pub allowed_origins: Vec<String>,
	/// Time open streams get to close on shutdown.
	pub shutdown_grace_ms: u64,
	/// The largest request body, in bytes.
	pub max_body_bytes: usize,
	/// Time a client has to send the headers of a request, and then as long for its body; the
	/// response is never timed.
	pub receive_timeout_ms: u64,
}

impl HttpConfig {
	#[must_use]
	pub fn shutdown_grace(&self) -> Duration {
		Duration::from_millis(self.shutdown_grace_ms)
	}

	#[must_use]
	pub fn receive_timeout(&self) -> Duration {
		Duration::from_millis(self.receive_timeout_ms)
	}
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogConfig {
	/// `tracing` filter directive, for example `info,rmcp=warn`.
	pub filter: String,
	pub format: LogFormat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogFormat {
	Text,
	Json,
}

/// The location service the tools call.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceConfig {
	/// The service's root, such as `http://127.0.0.1:43260`; plain HTTP only.
	pub url: Url,
	/// Bound on each request to the service, from sending it to reading the reply.
	pub request_timeout_ms: u64,
}

impl ServiceConfig {
	#[must_use]
	pub fn request_timeout(&self) -> Duration {
		Duration::from_millis(self.request_timeout_ms)
	}
}

/// The coordinate files `convert_file` reads.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilesConfig {
	/// The allowed directories. A relative one resolves against the configuration file's directory;
	/// once the file is loaded, each is canonical.
	pub roots: Vec<PathBuf>,
	/// The largest file read, in bytes.
	pub max_bytes: u64,
	/// The most points one file may hold.
	pub max_points: usize,
}

/// Batch jobs followed as tasks, or by a call that waits for its job.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TasksConfig {
	/// The interval a task suggests to poll at, and at which a waiting call reads its job while the
	/// event stream is down; at least [`MIN_POLL_INTERVAL_MS`].
	pub poll_interval_ms: u64,
}

impl TasksConfig {
	#[must_use]
	pub fn poll_interval(&self) -> Duration {
		Duration::from_millis(self.poll_interval_ms)
	}
}

/// The key that seals the `requestState` of the questions asked 2026-07-28 clients, so that
/// processes that share it accept each other's states.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestStateConfig {
	/// Base64, with the standard alphabet and padding, of at least 32 bytes.
	pub key: String,
}

impl RequestStateConfig {
	/// The bytes of `key`.
	///
	/// # Errors
	/// The problem, worded as [`ConfigError::Invalid`] words it, when `key` is not base64 or
	/// decodes to fewer bytes than a key needs.
	pub fn key_bytes(&self) -> Result<Vec<u8>, &'static str> {
		let bytes = STANDARD
			.decode(&self.key)
			.map_err(|_| "must be base64 with the standard alphabet and padding")?;
		if bytes.len() < RequestStateCodec::MIN_KEY_LENGTH {
			return Err("must decode to at least 32 bytes");
		}
		Ok(bytes)
	}
}

impl Config {
	/// Reads and validates the file at `path`, and canonicalizes the roots of `[files]`.
	///
	/// # Errors
	/// When the file cannot be read, does not parse, holds an unknown, missing or unusable key, or
	/// names a root that is not an existing directory.
	pub fn load(path: &Path) -> Result<Self, ConfigError> {
		let text = fs::read_to_string(path).map_err(|source| ConfigError::Read {
			path: path.to_owned(),
			source,
		})?;
		let mut config = Self::parse(&text, path)?;
		config.files.roots = config
			.files
			.roots
			.iter()
			.map(|root| canonical_root(path, root))
			.collect::<Result<_, _>>()?;
		Ok(config)
	}

	/// Parses `text`; `path` names the file in errors, and relative roots resolve against its
	/// directory.
	///
	/// # Errors
	/// When the text does not parse, or holds an unknown, missing or unusable key.
	pub fn parse(text: &str, path: &Path) -> Result<Self, ConfigError> {
		let mut config: Self = toml::from_str(text).map_err(|source| ConfigError::Parse {
			path: path.to_owned(),
			source,
		})?;
		// An empty host list would make rmcp accept every Host.
		if config.http.allowed_hosts.is_empty() {
			return Err(ConfigError::Invalid {
				path: path.to_owned(),
				key: "http.allowed_hosts",
				problem: "must list at least one host",
			});
		}
		if config.http.max_body_bytes == 0 {
			return Err(ConfigError::Invalid {
				path: path.to_owned(),
				key: "http.max_body_bytes",
				problem: "must be positive",
			});
		}
		if config.http.receive_timeout_ms == 0 {
			return Err(ConfigError::Invalid {
				path: path.to_owned(),
				key: "http.receive_timeout_ms",
				problem: "must be positive",
			});
		}
		// The client speaks plain HTTP only: the service listens on loopback or the Compose network.
		if config.service.url.scheme() != "http" {
			return Err(ConfigError::Invalid {
				path: path.to_owned(),
				key: "service.url",
				problem: "must be an http URL",
			});
		}
		if config.service.request_timeout_ms == 0 {
			return Err(ConfigError::Invalid {
				path: path.to_owned(),
				key: "service.request_timeout_ms",
				problem: "must be positive",
			});
		}
		let invalid = |key, problem| ConfigError::Invalid {
			path: path.to_owned(),
			key,
			problem,
		};
		if config.files.roots.is_empty() {
			return Err(invalid("files.roots", "must list at least one directory"));
		}
		if config.files.max_bytes == 0 {
			return Err(invalid("files.max_bytes", "must be positive"));
		}
		if config.files.max_points == 0 {
			return Err(invalid("files.max_points", "must be positive"));
		}
		if config.tasks.poll_interval_ms < MIN_POLL_INTERVAL_MS {
			return Err(invalid("tasks.poll_interval_ms", "must be at least 250"));
		}
		// The message names the key and never echoes its value.
		if let Some(request_state) = &config.request_state
			&& let Err(problem) = request_state.key_bytes()
		{
			return Err(invalid("request_state.key", problem));
		}
		let directory = path.parent().unwrap_or(Path::new(""));
		for root in &mut config.files.roots {
			*root = directory.join(&*root);
		}
		Ok(config)
	}
}

/// `root` with every link resolved, once it is an existing directory, in the usual form on Windows
/// rather than the `\\?\` one; `path` names the configuration file in errors.
fn canonical_root(path: &Path, root: &Path) -> Result<PathBuf, ConfigError> {
	let invalid = |problem| ConfigError::Root {
		path: path.to_owned(),
		root: root.to_owned(),
		problem,
	};
	let canonical = dunce::canonicalize(root).map_err(|_| invalid("does not exist"))?;
	if !canonical.is_dir() {
		return Err(invalid("is not a directory"));
	}
	Ok(canonical)
}
