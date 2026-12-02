//! The messages of the prompts: pure functions over validated arguments, the same in both
//! protocol eras.

use location_client::{coordinates::Frame, places::Place};
use rmcp::model::{PromptMessage, Role};

use crate::resources::{JSON_MIME_TYPE, to_json, uri::ResourceUri};

/// The one message of `convert-file`: convert the file at `path` into `to` and summarize it.
#[must_use]
pub fn convert_file(path: &str, to: Frame) -> Vec<PromptMessage> {
	vec![PromptMessage::new_text(
		Role::User,
		format!(
			"Convert the coordinate file `{path}` into the `{to}` frame with the `convert_file` \
			 tool. Then summarize the result: the number of points, the extent they cover, and a \
			 few of the converted points."
		),
	)]
}

/// The messages of `explore-place`: the place as a resource, then the request to look around it
/// within `radius` meters.
#[must_use]
pub fn explore_place(place: &Place, radius: f64) -> Vec<PromptMessage> {
	vec![
		place_resource(place),
		PromptMessage::new_text(
			Role::User,
			format!(
				"Explore the surroundings of the place `{}`, embedded above as `{}`. Find the saved \
				 places within {radius} meters of its latitude and longitude with the \
				 `find_nearby_places` tool. Describe each of them with its distance and bearing \
				 from the place; `measure_distance` gives the azimuths.",
				place.name,
				place_uri(place)
			),
		),
	]
}

/// The messages of `compare-places`: both places as resources, then the request to measure the
/// distance between them in every way and explain the differences.
#[must_use]
pub fn compare_places(from: &Place, to: &Place) -> Vec<PromptMessage> {
	vec![
		place_resource(from),
		place_resource(to),
		PromptMessage::new_text(
			Role::User,
			format!(
				"Compare the places `{}` (`{}`) and `{}` (`{}`), embedded above. Measure the \
				 distance between them with all three methods of the `measure_distance` tool: \
				 `geodesic`, `haversine` and `chord`. Then explain why the three distances differ.",
				from.name,
				place_uri(from),
				to.name,
				place_uri(to)
			),
		),
	]
}

fn place_uri(place: &Place) -> String {
	ResourceUri::Place(place.id.clone()).to_string()
}

/// The place as an embedded resource, holding the JSON the resource template serves.
fn place_resource(place: &Place) -> PromptMessage {
	PromptMessage::new_resource(
		Role::User,
		place_uri(place),
		Some(JSON_MIME_TYPE.to_owned()),
		Some(to_json(place)),
		None,
		None,
		None,
	)
}
