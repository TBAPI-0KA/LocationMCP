//! Composition root of Location MCP: configuration, logging, transports, shutdown, health check.

pub mod cli;
pub mod config;
pub mod healthcheck;
pub mod http;
pub mod logging;
pub mod shutdown;
pub mod stdio;
pub mod version;
