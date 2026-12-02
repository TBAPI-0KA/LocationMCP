//! Frames and points on WGS 84: angles in degrees, lengths in meters.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A coordinate frame: geodetic, Earth-centered Earth-fixed, or local East-North-Up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Frame {
	Llh,
	Ecef,
	Enu,
}

/// The frame's name as the service writes it: `llh`, `ecef` or `enu`.
impl fmt::Display for Frame {
	fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
		formatter.write_str(match self {
			Self::Llh => "llh",
			Self::Ecef => "ecef",
			Self::Enu => "enu",
		})
	}
}

/// Geodetic latitude and longitude in degrees, and the height above the ellipsoid in meters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LlhPoint {
	pub latitude: f64,
	pub longitude: f64,
	/// The service reads an absent height as 0, and so does the client.
	#[serde(default)]
	pub height: f64,
}

/// Earth-centered, Earth-fixed X, Y and Z in meters (EPSG:4978).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EcefPoint {
	pub x: f64,
	pub y: f64,
	pub z: f64,
}

/// East, North and Up in meters, in the tangent plane of an LLH origin.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EnuPoint {
	pub east: f64,
	pub north: f64,
	pub up: f64,
}
