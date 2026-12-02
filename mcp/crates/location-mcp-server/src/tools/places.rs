//! Saved places: pages of them, the search near a point, and creating, changing and deleting one.

use std::sync::Arc;

use location_client::{
	places::{NearbyPlaceList, NearbyQuery, Place, PlaceCreate, PlaceList, PlacePatch},
	service::LocationService,
};
use rmcp::handler::server::router::tool::ToolRouter;
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use super::{
	Definition, Effect, Halt, LinkedPlaces, asking_route,
	errors::{Subject, ToolFailure},
	linked_route, sampling_route,
};
use crate::{
	LocationMcpServer,
	elicitation::{
		forms,
		questioner::{Asked, Questioner},
		state::RequestStates,
	},
	legacy::sampling::describe_place,
};

/// The page size when a call names none, as in the service.
const DEFAULT_LIMIT: u32 = 50;

/// The routes of `list_places`, `find_nearby_places`, `create_place`, `update_place` and
/// `delete_place`; `delete_place` asks for confirmation, with states sealed by `states`.
#[must_use]
pub fn router(
	service: &Arc<dyn LocationService>,
	states: &RequestStates,
) -> ToolRouter<LocationMcpServer> {
	ToolRouter::new()
		.with_route(linked_route(&LIST_PLACES, service, list_places))
		.with_route(linked_route(
			&FIND_NEARBY_PLACES,
			service,
			find_nearby_places,
		))
		.with_route(linked_route(&CREATE_PLACE, service, create_place))
		.with_route(linked_route(&UPDATE_PLACE, service, update_place))
		// The place is gone once deleted, so its result links nothing.
		.with_route(asking_route(&DELETE_PLACE, service, states, delete_place))
}

/// The route of `describe_place`, which only legacy clients that declared sampling are offered.
#[must_use]
pub fn sampling_router(service: &Arc<dyn LocationService>) -> ToolRouter<LocationMcpServer> {
	ToolRouter::new().with_route(sampling_route(&DESCRIBE_PLACE, service, describe_place))
}

const LIST_PLACES: Definition = Definition {
	name: "list_places",
	title: "List places",
	description: "Lists the saved places in creation order, at most `limit` (1 to 100, default 50) \
		per page. While more places follow, the result carries `nextCursor`: pass it as `cursor` to \
		get the next page. Each place has its id, name, optional description, latitude and longitude \
		in degrees and height in meters on the WGS 84 datum, tags, and creation and update times.",
	effect: Effect::Reads,
	opens_map: true,
};

const FIND_NEARBY_PLACES: Definition = Definition {
	name: "find_nearby_places",
	title: "Find nearby places",
	description: "Finds the saved places within `radius` meters (more than 0, at most 21,000,000) of \
		the point at `latitude` and `longitude`, in degrees on the WGS 84 datum, nearest first and at \
		most `limit` (1 to 100, default 50). Each item is a place with its geodesic `distance` in \
		meters.",
	effect: Effect::Reads,
	opens_map: true,
};

const CREATE_PLACE: Definition = Definition {
	name: "create_place",
	title: "Create place",
	description: "Saves a place: `name` (1 to 100 characters, unique regardless of case), `latitude` \
		and `longitude` in degrees on the WGS 84 datum, and optionally `height` in meters above the \
		ellipsoid (default 0), `description` (up to 1,000 characters) and `tags` (up to 20, each 1 to \
		50 characters). Returns the place with its id.",
	effect: Effect::Creates,
	opens_map: true,
};

const UPDATE_PLACE: Definition = Definition {
	name: "update_place",
	title: "Update place",
	description: "Changes the place with `id`; members left out keep their values. `name` must stay \
		unique regardless of case; `latitude` and `longitude` are in degrees on the WGS 84 datum and \
		`height` in meters above the ellipsoid; `description` null removes the description; `tags` \
		replaces all tags. Returns the updated place.",
	effect: Effect::Changes,
	opens_map: true,
};

const DELETE_PLACE: Definition = Definition {
	name: "delete_place",
	title: "Delete place",
	description: "Deletes the place with `id`, as the place tools return it, once the user confirms \
		where the client can ask. Returns `deleted`, false when the user did not confirm, and \
		`place`: the place as it was before the deletion, or as it is when it was not deleted.",
	effect: Effect::Changes,
	opens_map: true,
};

const DESCRIBE_PLACE: Definition = Definition {
	name: "describe_place",
	title: "Describe place",
	description: "Asks the client's model for one factual sentence about the saved place with `id`, \
		as a gazetteer would give it, and stores the sentence as the place's description, replacing \
		any earlier one. Returns the updated place, with its latitude and longitude in degrees and \
		height in meters on the WGS 84 datum.",
	effect: Effect::Rewrites,
	opens_map: false,
};

/// The arguments of `list_places`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListPlacesArguments {
	/// The most places on the page, 1 to 100.
	#[serde(default = "default_limit")]
	#[schemars(range(min = 1, max = 100))]
	limit: u32,
	/// The `nextCursor` of the previous page, to continue after it.
	cursor: Option<String>,
}

/// The arguments of `find_nearby_places`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FindNearbyPlacesArguments {
	/// Geodetic latitude of the point in degrees, in [-90, 90].
	#[schemars(range(min = -90, max = 90))]
	latitude: f64,
	/// Longitude of the point in degrees, in [-180, 180].
	#[schemars(range(min = -180, max = 180))]
	longitude: f64,
	/// Meters, more than 0 and at most 21,000,000.
	#[schemars(range(max = 2.1e7), extend("exclusiveMinimum" = 0))]
	radius: f64,
	/// The most places to return, 1 to 100.
	#[serde(default = "default_limit")]
	#[schemars(range(min = 1, max = 100))]
	limit: u32,
}

/// The arguments of `create_place`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreatePlaceArguments {
	/// 1 to 100 characters once surrounding whitespace is trimmed; unique regardless of case.
	name: String,
	/// Geodetic latitude in degrees, in [-90, 90].
	#[schemars(range(min = -90, max = 90))]
	latitude: f64,
	/// Longitude in degrees, in [-180, 180].
	#[schemars(range(min = -180, max = 180))]
	longitude: f64,
	/// Meters above the ellipsoid, within ±1e9; 0 when omitted.
	#[serde(default)]
	#[schemars(range(min = -1e9, max = 1e9))]
	height: f64,
	/// Up to 1,000 characters.
	description: Option<String>,
	/// Up to 20 tags, each 1 to 50 characters.
	#[serde(default)]
	tags: Vec<String>,
}

/// The arguments of `update_place`: the id, and the members to change.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdatePlaceArguments {
	/// The id of the place to change.
	id: String,
	/// 1 to 100 characters once surrounding whitespace is trimmed; unique regardless of case.
	name: Option<String>,
	/// Up to 1,000 characters; null removes the description.
	// `skip_serializing_if` keeps `default: null` out of the schema: absent and null differ here.
	#[serde(
		default,
		deserialize_with = "present",
		skip_serializing_if = "Option::is_none"
	)]
	#[schemars(with = "Option<String>")]
	#[expect(
		clippy::option_option,
		reason = "absent leaves the description, null removes it, as in `PlacePatch`"
	)]
	description: Option<Option<String>>,
	/// Geodetic latitude in degrees, in [-90, 90].
	#[schemars(range(min = -90, max = 90))]
	latitude: Option<f64>,
	/// Longitude in degrees, in [-180, 180].
	#[schemars(range(min = -180, max = 180))]
	longitude: Option<f64>,
	/// Meters above the ellipsoid, within ±1e9.
	#[schemars(range(min = -1e9, max = 1e9))]
	height: Option<f64>,
	/// Up to 20 tags, each 1 to 50 characters; they replace the place's tags.
	tags: Option<Vec<String>>,
}

/// The arguments of `delete_place`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeletePlaceArguments {
	/// The id of the place to delete.
	id: String,
}

/// The output of `delete_place`.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct DeletePlaceOutput {
	/// True when the place was deleted; false when the user did not confirm.
	pub deleted: bool,
	/// The place as it was before the deletion, or as it is when it was not deleted.
	pub place: Place,
}

fn default_limit() -> u32 {
	DEFAULT_LIMIT
}

/// Reads a member that is present, `null` included, as `Some`; with `default`, an absent member
/// stays `None`.
fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
	D: Deserializer<'de>,
	T: Deserialize<'de>,
{
	T::deserialize(deserializer).map(Some)
}

/// `list_places`: one page, with the cursor of the next while more follow.
///
/// # Errors
/// When the service fails.
pub async fn list_places(
	service: Arc<dyn LocationService>,
	arguments: ListPlacesArguments,
) -> Result<PlaceList, ToolFailure> {
	service
		.list_places(arguments.limit, arguments.cursor)
		.await
		.map_err(|error| ToolFailure::service(&error, Subject::default()))
}

/// `find_nearby_places`: the places within the radius, nearest first.
///
/// # Errors
/// When the service fails.
pub async fn find_nearby_places(
	service: Arc<dyn LocationService>,
	arguments: FindNearbyPlacesArguments,
) -> Result<NearbyPlaceList, ToolFailure> {
	let query = NearbyQuery {
		latitude: arguments.latitude,
		longitude: arguments.longitude,
		radius: arguments.radius,
		limit: arguments.limit,
	};
	service
		.nearby_places(&query)
		.await
		.map_err(|error| ToolFailure::service(&error, Subject::default()))
}

/// `create_place`: the new place.
///
/// # Errors
/// When the name is taken or the service fails.
pub async fn create_place(
	service: Arc<dyn LocationService>,
	arguments: CreatePlaceArguments,
) -> Result<Place, ToolFailure> {
	let place = PlaceCreate {
		name: arguments.name,
		description: arguments.description,
		latitude: arguments.latitude,
		longitude: arguments.longitude,
		height: arguments.height,
		tags: arguments.tags,
	};
	service.create_place(&place).await.map_err(|error| {
		let subject = Subject {
			name: Some(&place.name),
			..Subject::default()
		};
		ToolFailure::service(&error, subject)
	})
}

/// `update_place`: the place after the change.
///
/// # Errors
/// When no place has the id, the new name is taken or the service fails.
pub async fn update_place(
	service: Arc<dyn LocationService>,
	arguments: UpdatePlaceArguments,
) -> Result<Place, ToolFailure> {
	let UpdatePlaceArguments {
		id,
		name,
		description,
		latitude,
		longitude,
		height,
		tags,
	} = arguments;
	let patch = PlacePatch {
		name,
		description,
		latitude,
		longitude,
		height,
		tags,
	};
	service.update_place(&id, &patch).await.map_err(|error| {
		let subject = Subject {
			id: Some(&id),
			name: patch.name.as_deref(),
			..Subject::default()
		};
		ToolFailure::service(&error, subject)
	})
}

/// `delete_place`: whether the place was deleted, and the place. It is read first, since the
/// service's deletion answers nothing: an unknown id is named without a question, and the
/// question names the place. The user confirms through `questioner`; a client that cannot be
/// asked deletes without a question, the host's tool approval and the destructive annotation
/// standing in.
///
/// # Errors
/// When no place has the id, while the client is asked, or when the service fails.
pub async fn delete_place(
	service: Arc<dyn LocationService>,
	questioner: Questioner,
	arguments: DeletePlaceArguments,
) -> Result<DeletePlaceOutput, Halt> {
	let id = arguments.id.as_str();
	let fail = |error| {
		let subject = Subject {
			id: Some(id),
			..Subject::default()
		};
		ToolFailure::service(&error, subject)
	};
	let place = service.get_place(id).await.map_err(fail)?;
	let confirmed = match questioner.ask(forms::deletion(&place)).await {
		Asked::Accepted(content) => confirms(content),
		Asked::Declined | Asked::Canceled => false,
		Asked::Unsupported => true,
		Asked::InputRequired(result) => return Err(Halt::Question(result)),
	};
	if confirmed {
		service.delete_place(id).await.map_err(fail)?;
	}
	Ok(DeletePlaceOutput {
		deleted: confirmed,
		place,
	})
}

/// Whether an accepted deletion form says `confirm` true.
fn confirms(content: Option<Value>) -> bool {
	content.is_some_and(|content| content["confirm"] == Value::Bool(true))
}

/// `create_place` and `update_place` link the place they return.
impl LinkedPlaces for Place {
	fn linked_places(&self) -> Vec<&Place> {
		vec![self]
	}
}

/// `list_places` links every place of the page.
impl LinkedPlaces for PlaceList {
	fn linked_places(&self) -> Vec<&Place> {
		self.items.iter().collect()
	}
}

/// `find_nearby_places` links every place it found.
impl LinkedPlaces for NearbyPlaceList {
	fn linked_places(&self) -> Vec<&Place> {
		self.items.iter().map(|item| &item.place).collect()
	}
}
