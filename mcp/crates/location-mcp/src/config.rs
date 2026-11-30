//! Configuration: one TOML file named by `--config`, strict about unknown and missing keys.

use std::{
	fs,
	net::SocketAddr,
	path::{Path, PathBuf},
	time::Duration,
};

use serde::Deserialize;
use url::Url;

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
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
	pub http: HttpConfig,
	pub log: LogConfig,
	pub service: ServiceConfig,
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

impl Config {
	/// Reads and validates the file at `path`.
	///
	/// # Errors
	/// When the file cannot be read, does not parse, or holds an unknown, missing or unusable key.
	pub fn load(path: &Path) -> Result<Self, ConfigError> {
		let text = fs::read_to_string(path).map_err(|source| ConfigError::Read {
			path: path.to_owned(),
			source,
		})?;
		Self::parse(&text, path)
	}

	/// Parses `text`; `path` only names the file in errors.
	///
	/// # Errors
	/// When the text does not parse, or holds an unknown, missing or unusable key.
	pub fn parse(text: &str, path: &Path) -> Result<Self, ConfigError> {
		let config: Self = toml::from_str(text).map_err(|source| ConfigError::Parse {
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
		Ok(config)
	}
}
