//! Saved places, and the search for places near a point.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A saved place, as the service holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Place {
	/// A UUID, version 7.
	pub id: String,
	/// Unique regardless of case.
	pub name: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub description: Option<String>,
	pub latitude: f64,
	pub longitude: f64,
	pub height: f64,
	pub tags: Vec<String>,
	/// ISO 8601 UTC with milliseconds, as the service writes it.
	pub created_at: String,
	pub updated_at: String,
}

/// `POST /api/v1/places`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlaceCreate {
	pub name: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub description: Option<String>,
	pub latitude: f64,
	pub longitude: f64,
	pub height: f64,
	pub tags: Vec<String>,
}

/// `PATCH /api/v1/places/{id}`: the members to change; the request carries only those set.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct PlacePatch {
	#[serde(skip_serializing_if = "Option::is_none")]
	pub name: Option<String>,
	/// `None` leaves the description as it is, `Some(None)` sends `null` and removes it, and
	/// `Some(Some(text))` sets it.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub description: Option<Option<String>>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub latitude: Option<f64>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub longitude: Option<f64>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub height: Option<f64>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub tags: Option<Vec<String>>,
}

/// A page of places in creation order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlaceList {
	pub items: Vec<Place>,
	/// Present while more places follow; passed back as the cursor of the next page, never decoded.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub next_cursor: Option<String>,
}

/// `GET /api/v1/places/nearby`: places within `radius` meters of a point, nearest first.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct NearbyQuery {
	pub latitude: f64,
	pub longitude: f64,
	pub radius: f64,
	pub limit: u32,
}

/// A place found near a point, with its geodesic distance in meters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct NearbyPlace {
	pub place: Place,
	pub distance: f64,
}

/// The places found near a point, nearest first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct NearbyPlaceList {
	pub items: Vec<NearbyPlace>,
}
