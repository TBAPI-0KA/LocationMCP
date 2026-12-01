//! Completion of the `id` of `location://places/{id}`: the ids of the places whose id or name
//! starts with what the user typed.

use location_client::{error::ServiceError, places::Place, service::LocationService};
use rmcp::{
	ErrorData,
	model::{CompleteRequestParams, CompleteResult, CompletionInfo},
};

use super::{service_error, uri::PLACE_TEMPLATE};

/// The most places a completion looks at; a prefix of a later place finds nothing.
pub const SCAN_LIMIT: usize = 1_000;
/// Places per request while scanning, the most the service answers at once.
const SCAN_PAGE_SIZE: u32 = 100;

/// The ids of the places whose id, or whose name compared without regard to case, starts with
/// `typed`, sorted by name and then id. At most 100, with `total` and `hasMore` when more match.
#[must_use]
pub fn place_ids(places: &[Place], typed: &str) -> CompletionInfo {
	let typed_lowercase = typed.to_lowercase();
	let mut matches: Vec<&Place> = places
		.iter()
		.filter(|place| {
			place.id.starts_with(typed) || place.name.to_lowercase().starts_with(&typed_lowercase)
		})
		.collect();
	matches.sort_by(|left, right| {
		left.name
			.cmp(&right.name)
			.then_with(|| left.id.cmp(&right.id))
	});
	let mut completion = CompletionInfo::default();
	completion.values = matches
		.iter()
		.take(CompletionInfo::MAX_VALUES)
		.map(|place| place.id.clone())
		.collect();
	if matches.len() > CompletionInfo::MAX_VALUES {
		completion.total = u32::try_from(matches.len()).ok();
		completion.has_more = Some(true);
	}
	completion
}

/// `completion/complete`: place ids for the `id` of `location://places/{id}`, among the first
/// [`SCAN_LIMIT`] places; no values for any other reference or argument.
///
/// # Errors
/// `-32603` when the service fails.
pub async fn complete(
	service: &dyn LocationService,
	request: &CompleteRequestParams,
) -> Result<CompleteResult, ErrorData> {
	let completes_place_id =
		request.r#ref.as_resource_uri() == Some(PLACE_TEMPLATE) && request.argument.name == "id";
	if !completes_place_id {
		return Ok(CompleteResult::default());
	}
	let places = scan(service).await.map_err(|error| service_error(&error))?;
	Ok(CompleteResult::new(place_ids(
		&places,
		&request.argument.value,
	)))
}

/// The first [`SCAN_LIMIT`] places, a page at a time; the place arguments of the prompts use it too.
///
/// # Errors
/// See [`ServiceError`].
pub async fn scan(service: &dyn LocationService) -> Result<Vec<Place>, ServiceError> {
	let mut places = Vec::new();
	let mut cursor = None;
	loop {
		let page = service.list_places(SCAN_PAGE_SIZE, cursor).await?;
		places.extend(page.items);
		cursor = page.next_cursor;
		if cursor.is_none() || places.len() >= SCAN_LIMIT {
			places.truncate(SCAN_LIMIT);
			return Ok(places);
		}
	}
}
