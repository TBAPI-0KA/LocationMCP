//! Geodesic measurements: distance, destination and area.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::coordinates::LlhPoint;

/// How a distance is measured: on the ellipsoid, on the mean sphere, or as the straight chord.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum DistanceMethod {
	#[default]
	Geodesic,
	Haversine,
	Chord,
}

/// `POST /api/v1/geodesy/distance`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct DistanceRequest {
	pub from: LlhPoint,
	pub to: LlhPoint,
	pub method: DistanceMethod,
}

/// The distance in meters, with the azimuths the method defines, in degrees clockwise from north.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DistanceResult {
	pub distance: f64,
	pub method: DistanceMethod,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub initial_azimuth: Option<f64>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub final_azimuth: Option<f64>,
}

/// `POST /api/v1/geodesy/destination`: where a geodesic from `origin` ends.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct DestinationRequest {
	pub origin: LlhPoint,
	/// Degrees clockwise from true north, in [0, 360).
	pub azimuth: f64,
	/// Meters.
	pub distance: f64,
}

/// The point reached, and the azimuth of the geodesic there.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DestinationResult {
	pub point: LlhPoint,
	pub final_azimuth: f64,
}

/// `POST /api/v1/geodesy/area`: a geodesic polygon of at least three vertices.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AreaRequest {
	pub vertices: Vec<LlhPoint>,
}

/// The area in square meters and the perimeter in meters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AreaResult {
	pub area: f64,
	pub perimeter: f64,
}
