//! Demo host of Location MCP: a terminal MCP host on the rmcp client.
//!
//! [`connection::Connection`] is the requests the host sends, and
//! [`connection::RmcpConnection`] sends them over stdio or Streamable HTTP, in 2026-07-28 or
//! 2025-11-25, with [`client::DemoClient`] answering what the server asks. [`questions::User`]
//! answers forms and sampling requests, and [`terminal::Terminal`] reads lines and prints.
//! [`session::Session`] runs one parsed [`commands::Command`] over them, for the one command of
//! the command line and for each line of [`repl`], until a [`cancellation::Cancellation`] that
//! Ctrl+C triggers; it follows tasks, and keeps the [`subscriptions::Subscriptions`]. With the
//! `mocks` feature, mockall derives a mock of each trait.

pub mod cancellation;
pub mod cli;
pub mod client;
pub mod commands;
pub mod config;
pub mod connection;
pub mod questions;
pub mod render;
pub mod repl;
pub mod session;
pub mod subscriptions;
pub mod terminal;
