//! The two questions as forms: the origin an ENU conversion lacks, and the confirmation of a
//! deletion.

use location_client::places::Place;
use rmcp::model::ElicitationSchema;

use super::Flow;
use crate::resources::place_coordinates;

/// A question for the user: the flow it belongs to, the message that says why it is asked, and
/// the form that takes the answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
	pub flow: Flow,
	pub message: String,
	pub schema: ElicitationSchema,
}

/// The question for the origin of an ENU conversion: `latitude` from -90 to 90 and `longitude`
/// from -180 to 180, both required, and `height`, 0 by default.
#[must_use]
pub fn origin() -> Question {
	let schema = ElicitationSchema::builder()
		.required_number_property("latitude", |latitude| {
			latitude
				.range(-90.0, 90.0)
				.title("Latitude")
				.description("Geodetic latitude in degrees, from -90 to 90.")
		})
		.required_number_property("longitude", |longitude| {
			longitude
				.range(-180.0, 180.0)
				.title("Longitude")
				.description("Longitude in degrees, from -180 to 180.")
		})
		.number_property("height", |height| {
			height
				.with_default(0.0)
				.title("Height")
				.description("Meters above the WGS 84 ellipsoid.")
		})
		.build_unchecked();
	Question {
		flow: Flow::Origin,
		message: "ENU coordinates are east, north and up offsets from an origin, and the call \
			gives none. Enter the origin on the WGS 84 datum."
			.to_owned(),
		schema,
	}
}

/// The question whether to delete `place`, naming it and its coordinates: `confirm`, false by
/// default.
#[must_use]
pub fn deletion(place: &Place) -> Question {
	let schema = ElicitationSchema::builder()
		.bool_property("confirm", |confirm| {
			confirm
				.with_default(false)
				.title("Delete the place")
				.description("The deletion cannot be undone.")
		})
		.build_unchecked();
	Question {
		flow: Flow::Deletion,
		message: format!(
			"Delete the place `{}` at {}?",
			place.name,
			place_coordinates(place)
		),
		schema,
	}
}
