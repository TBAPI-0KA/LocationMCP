//! The tool surface through a client of each era: the listing, argument errors, failures of the
//! service and the shape of results.

mod batch;
mod geodesy;
mod places;

use std::{sync::Arc, time::Duration};

use location_client::{
	conversions::SourcePoints,
	coordinates::LlhPoint,
	error::ServiceError,
	feed::MockEventFeed,
	measurements::{DistanceMethod, DistanceResult},
	service::{LocationService, MockLocationService},
};
use location_mcp_server::{
	LISTING_TTL_MS, LocationMcpServer,
	batch::{Batches, watcher::FeedJobWatcher},
	files::{FilePoints, MockFileAccess, PointLocation},
	subscriptions::{SubscriptionHub, hub::InMemorySubscriptionHub},
	tools::errors::SERVICE_UNAVAILABLE,
};
use rmcp::model::{CacheScope, ResultType, SamplingCapability, Tool};
use serde_json::{Value, json};

use crate::support::{
	ERAS, Era, call, connect, connect_client, connect_without_service, error_text, request_states,
	serve, spawn_server, structured, within,
};

/// The listing's order: by name.
const TOOL_NAMES: [&str; 11] = [
	"convert_coordinates",
	"convert_file",
	"convert_points",
	"create_place",
	"delete_place",
	"find_destination",
	"find_nearby_places",
	"list_places",
	"measure_area",
	"measure_distance",
	"update_place",
];

const READING_TOOLS: [&str; 6] = [
	"convert_coordinates",
	"find_destination",
	"find_nearby_places",
	"list_places",
	"measure_area",
	"measure_distance",
];

const PLACE_ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";

/// Arguments each tool accepts.
fn valid_arguments(tool: &str) -> Value {
	let point = json!({ "latitude": 48.8584, "longitude": 2.2945 });
	match tool {
		"convert_coordinates" => json!({ "from": "llh", "to": "ecef", "point": point }),
		"convert_points" => json!({ "from": "llh", "to": "ecef", "points": [point] }),
		"convert_file" => json!({ "path": "points.csv", "to": "ecef" }),
		"measure_distance" => json!({ "from": point, "to": point }),
		"find_destination" => json!({ "origin": point, "azimuth": 90, "distance": 1000 }),
		"measure_area" => json!({ "vertices": [point, point, point] }),
		"list_places" => json!({}),
		"find_nearby_places" => json!({ "latitude": 48.8584, "longitude": 2.2945, "radius": 1000 }),
		"create_place" => {
			json!({ "name": "Eiffel Tower", "latitude": 48.8584, "longitude": 2.2945 })
		}
		"update_place" => json!({ "id": PLACE_ID, "name": "Tour Eiffel" }),
		"delete_place" => json!({ "id": PLACE_ID }),
		_ => panic!("no arguments for {tool}"),
	}
}

async fn list(era: Era) -> Vec<Tool> {
	let client = connect_without_service(era).await;
	within("list tools", client.list_all_tools())
		.await
		.expect("tool listing")
}

fn tool<'a>(tools: &'a [Tool], name: &str) -> &'a Tool {
	tools
		.iter()
		.find(|tool| tool.name == name)
		.unwrap_or_else(|| panic!("{name} is listed"))
}

#[tokio::test]
async fn both_eras_list_the_eleven_tools_with_titles_and_descriptions() {
	for era in ERAS {
		let tools = list(era).await;
		let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
		assert_eq!(names, TOOL_NAMES, "{era:?}");
		for tool in &tools {
			assert!(tool.title.is_some(), "{} has a title", tool.name);
			assert!(
				tool.description.is_some(),
				"{} has a description",
				tool.name
			);
		}
	}
}

#[tokio::test]
async fn descriptions_state_the_datum_and_the_units() {
	let tools = list(Era::Modern).await;
	let description = |name: &str| {
		tool(&tools, name)
			.description
			.clone()
			.expect("a description")
	};
	let destination = description("find_destination");
	assert!(
		destination.contains("degrees clockwise from true north"),
		"{destination}"
	);
	assert!(destination.contains("`distance` meters"), "{destination}");
	// Every tool but `delete_place`, which takes an id only, reads or writes coordinates.
	for name in TOOL_NAMES
		.into_iter()
		.filter(|name| *name != "delete_place")
	{
		assert!(description(name).contains("WGS 84"), "{name}");
	}
}

#[tokio::test]
async fn the_listing_is_the_same_in_both_eras_and_matches_its_snapshot() {
	let modern = list(Era::Modern).await;
	assert_eq!(list(Era::Legacy).await, modern);
	insta::assert_json_snapshot!("tool_listing", modern);
}

#[tokio::test]
async fn a_legacy_client_with_sampling_also_gets_describe_place_and_its_listing_matches_its_snapshot()
 {
	let service: Arc<dyn LocationService> = Arc::new(MockLocationService::new());
	let hub: Arc<dyn SubscriptionHub> = Arc::new(InMemorySubscriptionHub::default());
	let mut config = Era::Legacy.client_config();
	config.capabilities.sampling = Some(SamplingCapability::default());
	let client = connect_client(spawn_server(&service, &hub), Era::Legacy, config).await;
	let tools = within("list tools", client.list_all_tools())
		.await
		.expect("tool listing");
	let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
	let mut expected = TOOL_NAMES.to_vec();
	expected.push("describe_place");
	expected.sort_unstable();
	assert_eq!(names, expected);
	let annotations = tool(&tools, "describe_place")
		.annotations
		.clone()
		.expect("annotations");
	assert_eq!(
		(
			annotations.read_only_hint,
			annotations.destructive_hint,
			annotations.idempotent_hint,
			annotations.open_world_hint,
		),
		(Some(false), Some(true), Some(false), Some(false))
	);
	insta::assert_json_snapshot!("tool_listing_with_sampling", tools);
}

#[tokio::test]
async fn modern_clients_may_cache_the_listing_publicly_for_five_minutes() {
	let modern = connect_without_service(Era::Modern).await;
	let page = within("list tools", modern.list_tools(None))
		.await
		.expect("tool listing");
	assert_eq!(page.ttl_ms, Some(LISTING_TTL_MS));
	assert_eq!(page.cache_scope, Some(CacheScope::Public));

	let legacy = connect_without_service(Era::Legacy).await;
	let page = within("list tools", legacy.list_tools(None))
		.await
		.expect("tool listing");
	assert_eq!(page.ttl_ms, None);
	assert_eq!(page.cache_scope, None);
}

#[tokio::test]
async fn annotations_follow_what_each_tool_does() {
	let tools = list(Era::Modern).await;
	for name in TOOL_NAMES {
		let annotations = tool(&tools, name).annotations.clone().expect("annotations");
		assert_eq!(annotations.open_world_hint, Some(false), "{name}");
		let expected = match name {
			name if READING_TOOLS.contains(&name) => (true, false, true),
			"create_place" | "convert_points" | "convert_file" => (false, false, false),
			"update_place" | "delete_place" => (false, true, true),
			_ => unreachable!(),
		};
		let actual = (
			annotations.read_only_hint,
			annotations.destructive_hint,
			annotations.idempotent_hint,
		);
		assert_eq!(
			actual,
			(Some(expected.0), Some(expected.1), Some(expected.2)),
			"{name}"
		);
	}
}

#[tokio::test]
async fn input_schemas_are_strict_objects_with_the_point_alternatives_inside() {
	let tools = list(Era::Modern).await;
	for tool in &tools {
		let schema = &tool.input_schema;
		assert_eq!(schema.get("type"), Some(&json!("object")), "{}", tool.name);
		assert_eq!(
			schema.get("additionalProperties"),
			Some(&json!(false)),
			"{}",
			tool.name
		);
		for combinator in ["anyOf", "oneOf", "allOf"] {
			assert!(
				!schema.contains_key(combinator),
				"{} {combinator}",
				tool.name
			);
		}
		assert!(
			tool.output_schema.is_some(),
			"{} has an output schema",
			tool.name
		);
	}
	let convert = tool(&tools, "convert_coordinates");
	let point = &convert.input_schema["properties"]["point"];
	assert_eq!(point["anyOf"].as_array().map(Vec::len), Some(3), "{point}");
}

#[tokio::test]
async fn arguments_that_do_not_match_the_schema_name_the_member() {
	let cases = [
		(
			"find_destination",
			json!({ "origin": { "latitude": 0, "longitude": 0 }, "azimuth": "north", "distance": 1 }),
			"azimuth",
		),
		(
			"delete_place",
			json!({ "id": PLACE_ID, "force": true }),
			"force",
		),
		(
			"measure_distance",
			json!({
				"from": { "latitude": 0, "longitude": 0 },
				"to": { "latitude": 1, "longitude": 1 },
				"method": "manhattan",
			}),
			"method",
		),
		(
			"create_place",
			json!({ "latitude": 0, "longitude": 0 }),
			"name",
		),
		(
			"measure_area",
			json!({ "vertices": [{ "latitude": 0 }, { "latitude": 1, "longitude": 1 }] }),
			"vertices[0]",
		),
	];
	for era in ERAS {
		// The mock has no expectations: a call to the service would fail the test.
		let client = connect_without_service(era).await;
		for (name, arguments, member) in &cases {
			let result = call(&client, name, arguments.clone()).await;
			let text = error_text(&result);
			assert!(text.contains(member), "{era:?} {name}: {text}");
		}
	}
}

#[tokio::test]
async fn every_tool_answers_one_sentence_naming_no_address_while_the_service_is_down() {
	let mut service = MockLocationService::new();
	service
		.expect_convert()
		.returning(|_| Err(ServiceError::Unavailable));
	service
		.expect_distance()
		.returning(|_| Err(ServiceError::Timeout));
	service
		.expect_destination()
		.returning(|_| Err(ServiceError::Unavailable));
	service
		.expect_area()
		.returning(|_| Err(ServiceError::Unavailable));
	service
		.expect_list_places()
		.returning(|_, _| Err(ServiceError::Unavailable));
	service
		.expect_nearby_places()
		.returning(|_| Err(ServiceError::Unavailable));
	service
		.expect_create_place()
		.returning(|_| Err(ServiceError::Unavailable));
	service
		.expect_update_place()
		.returning(|_, _| Err(ServiceError::Unavailable));
	service
		.expect_get_place()
		.returning(|_| Err(ServiceError::Unavailable));
	service
		.expect_submit_batch()
		.returning(|_| Err(ServiceError::Unavailable));
	let service: Arc<dyn LocationService> = Arc::new(service);
	let mut files = MockFileAccess::new();
	files.expect_read_points().returning(|_, _| {
		Ok(FilePoints {
			points: SourcePoints::Llh(vec![LlhPoint {
				latitude: 48.8584,
				longitude: 2.2945,
				height: 0.0,
			}]),
			locations: vec![PointLocation::Line(2)],
		})
	});
	let batches = Batches {
		files: Arc::new(files),
		// The batch is refused, so the watcher never subscribes to the feed.
		watcher: Arc::new(FeedJobWatcher::new(
			Arc::clone(&service),
			Arc::new(MockEventFeed::new()),
			Duration::from_secs(1),
		)),
		poll_interval: Duration::from_secs(1),
	};
	let hub: Arc<dyn SubscriptionHub> = Arc::new(InMemorySubscriptionHub::default());
	for era in ERAS {
		let io = serve(
			LocationMcpServer::new("dev", &service, &hub, &batches, &request_states()),
			64 * 1024,
		);
		let client = connect_client(io, era, era.client_config()).await;
		for name in TOOL_NAMES {
			let result = call(&client, name, valid_arguments(name)).await;
			let text = error_text(&result);
			assert_eq!(text, SERVICE_UNAVAILABLE, "{era:?} {name}");
			assert!(
				!text.contains("127.0.0.1") && !text.contains("http"),
				"{text}"
			);
		}
	}
}

#[tokio::test]
async fn results_carry_a_result_type_for_modern_clients_only() {
	let mut service = MockLocationService::new();
	service.expect_distance().returning(|_| {
		Ok(DistanceResult {
			distance: 0.0,
			method: DistanceMethod::Geodesic,
			initial_azimuth: None,
			final_azimuth: None,
		})
	});
	let service = Arc::new(service);
	let mut contents = Vec::new();
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		let result = call(
			&client,
			"measure_distance",
			valid_arguments("measure_distance"),
		)
		.await;
		let expected = match era {
			Era::Modern => Some(ResultType::COMPLETE),
			Era::Legacy => None,
		};
		assert_eq!(result.result_type, expected, "{era:?}");
		contents.push((structured(&result).clone(), result.content.clone()));
	}
	assert_eq!(contents[0], contents[1]);
}
