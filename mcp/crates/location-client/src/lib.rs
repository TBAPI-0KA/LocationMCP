//! Client of the location service: its REST API and its event stream, behind traits.
//!
//! [`service::LocationService`] has one method per endpoint the MCP server uses, and
//! [`http::HttpLocationService`] implements it over HTTP. [`feed::EventFeed`] hands the service's
//! events to any number of subscribers over one connection, which [`feed::EventFollower`] keeps
//! open. The DTO modules mirror the service's contracts. With the `mocks` feature, mockall derives
//! a mock of each trait.

pub mod conversions;
pub mod coordinates;
pub mod error;
pub mod events;
pub mod feed;
pub mod http;
pub mod jobs;
pub mod measurements;
pub mod places;
pub mod problems;
pub mod service;
