//! The `healthcheck` subcommand: `GET /health` at the configured address.

use std::{
	net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
	time::Duration,
};

use anyhow::Context;

use crate::config::HttpConfig;

const TIMEOUT: Duration = Duration::from_secs(3);

/// Succeeds when the HTTP transport answers `/health` with 200.
///
/// # Errors
/// When nothing answers or the answer is not 200.
pub async fn run(config: &HttpConfig) -> anyhow::Result<()> {
	let url = format!("http://{}/health", connect_address(config.bind));
	reqwest::Client::builder()
		.no_proxy()
		.timeout(TIMEOUT)
		.build()?
		.get(&url)
		.send()
		.await
		.with_context(|| format!("GET {url}"))?
		.error_for_status()
		.with_context(|| format!("GET {url}"))?;
	Ok(())
}

/// Address a client connects to for `bind`.
///
/// A client cannot connect to an unspecified address (Windows refuses it), so it goes to loopback.
#[must_use]
pub fn connect_address(bind: SocketAddr) -> SocketAddr {
	let ip = match bind.ip() {
		IpAddr::V4(ip) if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
		IpAddr::V6(ip) if ip.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
		ip => ip,
	};
	SocketAddr::new(ip, bind.port())
}
