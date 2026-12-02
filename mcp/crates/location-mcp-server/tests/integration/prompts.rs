//! The prompt surface through a client of each era: the listing and its cache hints, the prompts
//! and their errors, and the completion of their arguments.

use std::{path::Path, sync::Arc, time::Duration};

use location_client::{
	error::ServiceError,
	places::{Place, PlaceList},
	problems::{ABOUT_BLANK, ProblemDetails},
	service::{LocationService, MockLocationService},
};
use location_mcp_server::{
	LISTING_TTL_MS, LocationMcpServer,
	batch::{Batches, watcher::MockJobWatcher},
	files::MockFileAccess,
	subscriptions::{SubscriptionHub, hub::InMemorySubscriptionHub},
	tools::errors::SERVICE_UNAVAILABLE,
};
use rmcp::{
	ErrorData, ServiceError as ClientError,
	model::{
		ArgumentInfo, CacheScope, CompleteRequestParams, CompletionInfo, ErrorCode,
		GetPromptRequestParams, GetPromptResult, Reference, ResourceContents,
	},
};
use serde_json::{Value, json};

use crate::support::{
	Client, ERAS, Era, connect, connect_client, connect_without_service, request_states, serve,
	within,
};

const LOUVRE_ID: &str = "0197f3a2-6c1e-7b52-9d4a-000000000001";
const BIG_BEN_ID: &str = "0197f3a2-6c1e-7b52-9d4a-000000000002";

fn place(id: &str, name: &str) -> Place {
	Place {
		id: id.to_owned(),
		name: name.to_owned(),
		description: None,
		latitude: 48.8606,
		longitude: 2.3376,
		height: 0.0,
		tags: Vec::new(),
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-15T10:00:00.000Z".to_owned(),
	}
}

fn problem(status: u16) -> ServiceError {
	ServiceError::Problem(ProblemDetails {
		problem_type: ABOUT_BLANK.to_owned(),
		title: "Problem".to_owned(),
		status,
		detail: None,
		errors: Vec::new(),
		job_status: None,
	})
}

/// A service that holds the Louvre and Big Ben.
fn service_with_places() -> Arc<MockLocationService> {
	let mut service = MockLocationService::new();
	service.expect_get_place().returning(|id| match id {
		LOUVRE_ID => Ok(place(LOUVRE_ID, "Louvre")),
		BIG_BEN_ID => Ok(place(BIG_BEN_ID, "Big Ben")),
		_ => Err(problem(404)),
	});
	service.expect_list_places().returning(|_, _| {
		Ok(PlaceList {
			items: vec![place(LOUVRE_ID, "Louvre"), place(BIG_BEN_ID, "Big Ben")],
			next_cursor: None,
		})
	});
	Arc::new(service)
}

async fn get(client: &Client, name: &str, arguments: &Value) -> Result<GetPromptResult, ErrorData> {
	let Value::Object(arguments) = arguments else {
		panic!("prompt arguments are an object");
	};
	let request = GetPromptRequestParams::new(name).with_arguments(arguments.clone());
	match within(name, client.get_prompt(request)).await {
		Ok(result) => Ok(result),
		Err(ClientError::McpError(error)) => Err(error),
		Err(error) => panic!("{name}: {error}"),
	}
}

async fn complete(client: &Client, prompt: &str, argument: &str, typed: &str) -> CompletionInfo {
	let request = CompleteRequestParams::new(
		Reference::for_prompt(prompt),
		ArgumentInfo::new(argument, typed),
	);
	within("complete", client.complete(request))
		.await
		.expect("a completion")
		.completion
}

fn request_text(result: &GetPromptResult) -> &str {
	&result
		.messages
		.last()
		.and_then(|message| message.content.as_text())
		.expect("a text request last")
		.text
}

#[tokio::test]
async fn both_eras_declare_prompts_without_list_changes() {
	for era in ERAS {
		let client = connect_without_service(era).await;
		let info = client.peer_info().expect("server peer info");
		let prompts = info.capabilities.prompts.as_ref().expect("prompts");
		assert_eq!(prompts.list_changed, None, "{era:?}");
	}
}

#[tokio::test]
async fn the_three_prompts_are_listed_alike_in_both_eras_and_match_their_snapshot() {
	let mut listings = Vec::new();
	for era in ERAS {
		let client = connect_without_service(era).await;
		let prompts = within("list prompts", client.list_all_prompts())
			.await
			.expect("prompt listing");
		listings.push(prompts);
	}
	assert_eq!(listings[0], listings[1]);
	insta::assert_json_snapshot!("prompt_listing", listings[0]);
}

#[tokio::test]
async fn modern_clients_may_cache_the_listing_for_five_minutes() {
	for era in ERAS {
		let client = connect_without_service(era).await;
		let listing = within("list prompts", client.list_prompts(None))
			.await
			.expect("prompt listing");
		let expected = match era {
			Era::Modern => (Some(LISTING_TTL_MS), Some(CacheScope::Public)),
			Era::Legacy => (None, None),
		};
		assert_eq!((listing.ttl_ms, listing.cache_scope), expected, "{era:?}");
	}
}

#[tokio::test]
async fn convert_file_asks_for_the_conversion_without_the_service() {
	for era in ERAS {
		let client = connect_without_service(era).await;
		let result = get(
			&client,
			"convert-file",
			&json!({ "path": "samples/capitals.csv", "to": "ecef" }),
		)
		.await
		.expect("a prompt");
		assert_eq!(result.messages.len(), 1);
		let text = request_text(&result);
		for expected in ["convert_file", "samples/capitals.csv", "ecef"] {
			assert!(text.contains(expected), "{era:?} {expected}: {text}");
		}
	}
}

#[tokio::test]
async fn explore_place_embeds_the_place_and_names_the_radius() {
	let service = service_with_places();
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		let default = get(&client, "explore-place", &json!({ "place": LOUVRE_ID }))
			.await
			.expect("a prompt");
		assert_eq!(default.messages.len(), 2, "{era:?}");
		let embedded = default.messages[0]
			.content
			.as_resource()
			.expect("an embedded place");
		let ResourceContents::TextResourceContents { uri, text, .. } = &embedded.resource else {
			panic!("a text resource");
		};
		assert_eq!(uri, &format!("location://places/{LOUVRE_ID}"));
		let json: Value = serde_json::from_str(text).expect("the text is JSON");
		assert_eq!(json["name"], "Louvre");
		assert!(request_text(&default).contains("10000 meters"), "{era:?}");
		let given = get(
			&client,
			"explore-place",
			&json!({ "place": LOUVRE_ID, "radius": "5000" }),
		)
		.await
		.expect("a prompt");
		assert!(request_text(&given).contains("5000 meters"), "{era:?}");
	}
}

#[tokio::test]
async fn compare_places_answers_the_same_messages_in_both_eras() {
	let service = service_with_places();
	let mut results = Vec::new();
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		let result = get(
			&client,
			"compare-places",
			&json!({ "from": LOUVRE_ID, "to": BIG_BEN_ID }),
		)
		.await
		.expect("a prompt");
		results.push(result.messages);
	}
	assert_eq!(results[0], results[1]);
	assert_eq!(results[0].len(), 3);
	assert!(
		results[0]
			.iter()
			.take(2)
			.all(|message| message.content.as_resource().is_some())
	);
	let request = results[0][2].content.as_text().expect("a request");
	for method in ["geodesic", "haversine", "chord"] {
		assert!(request.text.contains(method), "{method}");
	}
}

#[tokio::test]
async fn bad_arguments_are_invalid_params_naming_the_argument() {
	let service = service_with_places();
	let cases = [
		(
			"explore-place",
			json!({ "place": BIG_BEN_ID.replace('2', "3") }),
			"`place`",
		),
		(
			"compare-places",
			json!({ "from": LOUVRE_ID, "to": "nowhere" }),
			"`to`",
		),
		(
			"compare-places",
			json!({ "from": "nowhere", "to": LOUVRE_ID }),
			"`from`",
		),
		(
			"convert-file",
			json!({ "path": "a.csv", "to": "utm" }),
			"`to`",
		),
		(
			"explore-place",
			json!({ "place": LOUVRE_ID, "radius": "far" }),
			"`radius`",
		),
		("explore-place", json!({ "radius": "5000" }), "`place`"),
		("convert-file", json!({ "to": "ecef" }), "`path`"),
	];
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		for (prompt, arguments, name) in &cases {
			let error = get(&client, prompt, arguments)
				.await
				.expect_err("invalid arguments");
			assert_eq!(error.code, ErrorCode::INVALID_PARAMS, "{era:?} {arguments}");
			assert!(
				error.message.contains(name),
				"{era:?} {arguments}: {}",
				error.message
			);
		}
	}
}

#[tokio::test]
async fn an_unknown_prompt_is_invalid_params() {
	for era in ERAS {
		let client = connect_without_service(era).await;
		let error = get(&client, "nowhere", &json!({}))
			.await
			.expect_err("no such prompt");
		assert_eq!(error.code, ErrorCode::INVALID_PARAMS, "{era:?}");
	}
}

#[tokio::test]
async fn an_unreachable_service_is_an_internal_error_with_a_fixed_sentence() {
	let mut service = MockLocationService::new();
	service
		.expect_get_place()
		.returning(|_| Err(ServiceError::Unavailable));
	let service = Arc::new(service);
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		let error = get(
			&client,
			"compare-places",
			&json!({ "from": LOUVRE_ID, "to": BIG_BEN_ID }),
		)
		.await
		.expect_err("the service is down");
		assert_eq!(error.code, ErrorCode::INTERNAL_ERROR, "{era:?}");
		assert_eq!(error.message, SERVICE_UNAVAILABLE);
		assert!(!error.message.contains("127.0.0.1") && !error.message.contains("http"));
	}
}

#[tokio::test]
async fn frames_radii_and_place_ids_complete() {
	let service = service_with_places();
	for era in ERAS {
		let client = connect(service.clone(), era).await;
		let frames = complete(&client, "convert-file", "to", "e").await;
		assert_eq!(frames.values, ["ecef", "enu"], "{era:?}");
		let radii = complete(&client, "explore-place", "radius", "5").await;
		assert_eq!(radii.values, ["5000", "50000"], "{era:?}");
		for (prompt, argument) in [
			("explore-place", "place"),
			("compare-places", "from"),
			("compare-places", "to"),
		] {
			let ids = complete(&client, prompt, argument, "lou").await;
			assert_eq!(ids.values, [LOUVRE_ID], "{era:?} {prompt} {argument}");
		}
		let nothing = complete(&client, "compare-places", "place", "lou").await;
		assert!(nothing.values.is_empty(), "{era:?}");
	}
}

#[tokio::test]
async fn the_path_completes_from_the_allowed_directories_only() {
	let working_dir = dunce::canonicalize(".").expect("a working directory");
	let inside = working_dir.join("samples").join("capitals.csv");
	let outside = if cfg!(windows) {
		Path::new("Z:\\data").join("route.geojson")
	} else {
		Path::new("/data").join("route.geojson")
	};
	let candidates = vec![
		inside,
		outside.clone(),
		working_dir.join("samples").join("notes.txt"),
	];
	for era in ERAS {
		let mut files = MockFileAccess::new();
		files.expect_working_dir().return_const(working_dir.clone());
		let listed = candidates.clone();
		files
			.expect_candidates()
			.withf(|depth| *depth == 3)
			.returning(move |_| listed.clone());
		let service: Arc<dyn LocationService> = Arc::new(MockLocationService::new());
		let hub: Arc<dyn SubscriptionHub> = Arc::new(InMemorySubscriptionHub::default());
		let batches = Batches {
			files: Arc::new(files),
			watcher: Arc::new(MockJobWatcher::new()),
			poll_interval: Duration::from_secs(1),
		};
		let io = serve(
			LocationMcpServer::new("dev", &service, &hub, &batches, &request_states()),
			64 * 1024,
		);
		let client = connect_client(io, era, era.client_config()).await;
		let relative = complete(&client, "convert-file", "path", "samples/").await;
		assert_eq!(relative.values, ["samples/capitals.csv"], "{era:?}");
		let all = complete(&client, "convert-file", "path", "").await;
		assert_eq!(
			all.values,
			{
				let mut expected = vec![
					"samples/capitals.csv".to_owned(),
					outside.display().to_string(),
				];
				expected.sort();
				expected
			},
			"{era:?}"
		);
	}
}
