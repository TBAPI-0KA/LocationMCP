//! The Streamable HTTP transport on an ephemeral port: allowlists, request limits, both eras, a
//! stateless tool call, a listen stream, health, shutdown.

use std::{net::SocketAddr, sync::Arc, time::Duration};

use crate::support::{
	ALLOWED_ORIGIN, GRACE_MS, MAX_BODY_BYTES, RECEIVE_TIMEOUT_MS, VERSION, eventually,
	free_address, start_server, start_server_with, within, write_config,
};
use axum::{Router, routing::post};
use location_client::{
	events::{EventPayload, ServiceEvent},
	feed::{FeedSignal, FeedSubscription, MockEventFeed},
	http::{HttpClientConfig, HttpLocationService},
	places::Place,
	service::MockLocationService,
};
use location_mcp_server::{
	subscriptions::{SubscriptionHub, hub::InMemorySubscriptionHub, relay::EventRelay},
	tools::errors::SERVICE_UNAVAILABLE,
};
use reqwest::{Client, RequestBuilder, Response, StatusCode};
use serde_json::{Value, json};
use tokio::{
	io::{AsyncReadExt, AsyncWriteExt},
	net::{TcpListener, TcpStream},
	process::Command,
	sync::broadcast,
};

const ACCEPT: &str = "application/json, text/event-stream";

/// A client that opens a connection per request: the server closes one left idle for the receive
/// timeout, which a reused connection could meet halfway through a request.
fn client() -> Client {
	Client::builder()
		.no_proxy()
		.pool_max_idle_per_host(0)
		.build()
		.expect("client")
}

/// The `_meta` every 2026-07-28 request carries.
fn modern_meta() -> Value {
	json!({
		"io.modelcontextprotocol/protocolVersion": "2026-07-28",
		"io.modelcontextprotocol/clientInfo": { "name": "test", "version": "0" },
		"io.modelcontextprotocol/clientCapabilities": {},
	})
}

fn discover_request(client: &Client, url: &str) -> RequestBuilder {
	let body = json!({
		"jsonrpc": "2.0",
		"id": 1,
		"method": "server/discover",
		"params": { "_meta": modern_meta() },
	});
	client
		.post(url)
		.header("Accept", ACCEPT)
		.header("Content-Type", "application/json")
		.header("MCP-Protocol-Version", "2026-07-28")
		.header("Mcp-Method", "server/discover")
		.body(body.to_string())
}

/// A stateless 2026-07-28 `tools/call` of `measure_area`.
fn measure_area_request(client: &Client, url: &str) -> RequestBuilder {
	let vertices = json!([
		{ "latitude": 0, "longitude": 0 },
		{ "latitude": 0, "longitude": 1 },
		{ "latitude": 1, "longitude": 1 },
	]);
	let body = json!({
		"jsonrpc": "2.0",
		"id": 2,
		"method": "tools/call",
		"params": {
			"_meta": modern_meta(),
			"name": "measure_area",
			"arguments": { "vertices": vertices },
		},
	});
	client
		.post(url)
		.header("Accept", ACCEPT)
		.header("Content-Type", "application/json")
		.header("MCP-Protocol-Version", "2026-07-28")
		.header("Mcp-Method", "tools/call")
		.header("Mcp-Name", "measure_area")
		.body(body.to_string())
}

/// A stateless 2026-07-28 `subscriptions/listen` for the resource at `uri`.
fn listen_request(client: &Client, url: &str, uri: &str) -> RequestBuilder {
	let body = json!({
		"jsonrpc": "2.0",
		"id": 7,
		"method": "subscriptions/listen",
		"params": {
			"_meta": modern_meta(),
			"notifications": { "resourceSubscriptions": [uri] },
		},
	});
	client
		.post(url)
		.header("Accept", ACCEPT)
		.header("Content-Type", "application/json")
		.header("MCP-Protocol-Version", "2026-07-28")
		.header("Mcp-Method", "subscriptions/listen")
		.body(body.to_string())
}

/// The next JSON-RPC message of a server-sent event stream; events without data, such as
/// keep-alive comments, are skipped. `buffer` keeps what arrived past the message.
async fn next_message(response: &mut Response, buffer: &mut String) -> Value {
	within("an event", async {
		loop {
			if let Some(end) = buffer.find("\n\n") {
				let event: String = buffer.drain(..end + 2).collect();
				let data: Vec<&str> = event
					.lines()
					.filter_map(|line| line.strip_prefix("data:"))
					.map(str::trim_start)
					.collect();
				if !data.is_empty() {
					return serde_json::from_str(&data.join("\n")).expect("JSON data");
				}
				continue;
			}
			let chunk = response
				.chunk()
				.await
				.expect("a chunk")
				.expect("an open stream");
			buffer.push_str(&String::from_utf8_lossy(&chunk).replace("\r\n", "\n"));
		}
	})
	.await
}

fn legacy_post(client: &Client, url: &str, session: Option<&str>, body: &Value) -> RequestBuilder {
	let request = client
		.post(url)
		.header("Accept", ACCEPT)
		.header("Content-Type", "application/json")
		.body(body.to_string());
	match session {
		Some(id) => request
			.header("Mcp-Session-Id", id)
			.header("MCP-Protocol-Version", "2025-11-25"),
		None => request,
	}
}

fn initialize_body() -> Value {
	json!({
		"jsonrpc": "2.0",
		"id": 1,
		"method": "initialize",
		"params": {
			"protocolVersion": "2025-11-25",
			"capabilities": {},
			"clientInfo": { "name": "test", "version": "0" },
		},
	})
}

fn session_id(response: &Response) -> String {
	response
		.headers()
		.get("mcp-session-id")
		.expect("Mcp-Session-Id header")
		.to_str()
		.expect("session id text")
		.to_owned()
}

/// Opens a legacy session and its standalone stream.
async fn open_stream(client: &Client, url: &str) -> Response {
	let initialize = legacy_post(client, url, None, &initialize_body())
		.send()
		.await
		.expect("response");
	let session = session_id(&initialize);
	let initialized = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
	legacy_post(client, url, Some(&session), &initialized)
		.send()
		.await
		.expect("response");

	let stream = client
		.get(url)
		.header("Accept", "text/event-stream")
		.header("Mcp-Session-Id", &session)
		.header("MCP-Protocol-Version", "2025-11-25")
		.send()
		.await
		.expect("open stream");
	assert_eq!(stream.status(), StatusCode::OK);
	stream
}

/// Sends `request` verbatim on a new connection, and reads what the server sends until it closes
/// the connection.
async fn exchange_raw(addr: SocketAddr, request: &str) -> String {
	let mut connection = TcpStream::connect(addr).await.expect("connect");
	connection
		.write_all(request.as_bytes())
		.await
		.expect("send the request");
	let mut response = Vec::new();
	within(
		"the server closes the connection",
		connection.read_to_end(&mut response),
	)
	.await
	.expect("read the response");
	String::from_utf8_lossy(&response).into_owned()
}

#[tokio::test]
async fn modern_request_is_answered_without_a_session() {
	let server = start_server().await;
	let response = within(
		"discover",
		discover_request(&client(), &server.url("/mcp")).send(),
	)
	.await
	.expect("response");
	assert_eq!(response.status(), StatusCode::OK);
	assert!(response.headers().get("mcp-session-id").is_none());
	let body = response.text().await.expect("body");
	assert!(body.contains(r#""resultType":"complete""#), "{body}");
	assert!(body.contains("2026-07-28"), "{body}");
	assert!(body.contains("location-mcp"), "{body}");
}

#[tokio::test]
async fn a_stateless_tool_call_answers_unavailable_until_the_service_comes_up() {
	let service_address = free_address();
	let service = HttpLocationService::new(&HttpClientConfig {
		base_url: format!("http://{service_address}")
			.parse()
			.expect("service URL"),
		request_timeout: Duration::from_secs(5),
	})
	.expect("service client");
	let server = start_server_with(
		Arc::new(service),
		Arc::new(InMemorySubscriptionHub::default()),
	)
	.await;
	let client = client();
	let url = server.url("/mcp");

	let down = within("tool call", measure_area_request(&client, &url).send())
		.await
		.expect("response");
	assert_eq!(down.status(), StatusCode::OK);
	assert!(down.headers().get("mcp-session-id").is_none());
	let body = down.text().await.expect("body");
	assert!(body.contains(r#""isError":true"#), "{body}");
	assert!(body.contains(SERVICE_UNAVAILABLE), "{body}");
	assert!(!body.contains(&service_address.to_string()), "{body}");

	let listener = TcpListener::bind(service_address)
		.await
		.expect("bind the service address");
	let stub = Router::new().route(
		"/api/v1/geodesy/area",
		post(|| async { axum::Json(json!({ "area": 1.5, "perimeter": 6.0 })) }),
	);
	tokio::spawn(async move { axum::serve(listener, stub).await });

	let up = within("tool call", measure_area_request(&client, &url).send())
		.await
		.expect("response");
	assert_eq!(up.status(), StatusCode::OK);
	let body = up.text().await.expect("body");
	assert!(
		body.contains(r#""structuredContent":{"area":1.5,"perimeter":6.0}"#),
		"{body}"
	);
	assert!(body.contains(r#""isError":false"#), "{body}");
	assert!(body.contains(r#""resultType":"complete""#), "{body}");
}

#[tokio::test]
async fn a_listen_stream_is_acknowledged_then_carries_tagged_notifications() {
	let uri = "location://places/0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";
	let (signals, receiver) = broadcast::channel(16);
	let mut feed = MockEventFeed::new();
	feed.expect_subscribe()
		.return_once(move || FeedSubscription::new(receiver));
	let hub = Arc::new(InMemorySubscriptionHub::default());
	EventRelay::new(Arc::clone(&hub) as Arc<dyn SubscriptionHub>).spawn(&feed);
	let server = start_server_with(Arc::new(MockLocationService::new()), hub.clone()).await;

	let mut stream = within(
		"listen",
		listen_request(&client(), &server.url("/mcp"), uri).send(),
	)
	.await
	.expect("response");
	assert_eq!(stream.status(), StatusCode::OK);
	assert!(stream.headers().get("mcp-session-id").is_none());
	let mut buffer = String::new();
	let acknowledgement = next_message(&mut stream, &mut buffer).await;
	assert_eq!(
		acknowledgement["method"], "notifications/subscriptions/acknowledged",
		"{acknowledgement}"
	);
	assert_eq!(
		acknowledgement["params"]["notifications"],
		json!({ "resourceSubscriptions": [uri] })
	);
	assert_eq!(
		acknowledgement["params"]["_meta"]["io.modelcontextprotocol/subscriptionId"],
		7
	);

	// rmcp acknowledges the stream before the handler adds it to the hub.
	eventually("the stream in the hub", || {
		!hub.subscribed_uris().is_empty()
	})
	.await;
	let place = Place {
		id: "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90".to_owned(),
		name: "Louvre".to_owned(),
		description: None,
		latitude: 48.8606,
		longitude: 2.3376,
		height: 0.0,
		tags: Vec::new(),
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:53.589Z".to_owned(),
	};
	let event = ServiceEvent {
		id: 1,
		payload: EventPayload::PlaceUpdated(place),
	};
	signals
		.send(FeedSignal::Event(event))
		.expect("the relay follows the feed");
	let update = next_message(&mut stream, &mut buffer).await;
	assert_eq!(
		update["method"], "notifications/resources/updated",
		"{update}"
	);
	assert_eq!(update["params"]["uri"], uri);
	assert_eq!(
		update["params"]["_meta"]["io.modelcontextprotocol/subscriptionId"],
		7
	);

	// Closing the stream ends the subscription.
	drop(stream);
	eventually("the stream leaves the hub", || {
		hub.subscribed_uris().is_empty()
	})
	.await;
}

#[tokio::test]
async fn legacy_initialize_opens_a_session_that_serves_later_requests() {
	let server = start_server().await;
	let client = client();
	let url = server.url("/mcp");

	let initialize = within(
		"initialize",
		legacy_post(&client, &url, None, &initialize_body()).send(),
	)
	.await
	.expect("response");
	assert_eq!(initialize.status(), StatusCode::OK);
	let session = session_id(&initialize);
	let body = initialize.text().await.expect("body");
	assert!(body.contains("2025-11-25"), "{body}");

	let initialized = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
	let accepted = legacy_post(&client, &url, Some(&session), &initialized)
		.send()
		.await
		.expect("response");
	assert_eq!(accepted.status(), StatusCode::ACCEPTED);

	let ping = json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" });
	let answer = within(
		"ping",
		legacy_post(&client, &url, Some(&session), &ping).send(),
	)
	.await
	.expect("response");
	assert_eq!(answer.status(), StatusCode::OK);
}

#[tokio::test]
async fn allowed_origin_is_served() {
	let server = start_server().await;
	let response = discover_request(&client(), &server.url("/mcp"))
		.header("Origin", ALLOWED_ORIGIN)
		.send()
		.await
		.expect("response");
	assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn foreign_origin_is_refused() {
	let server = start_server().await;
	let response = discover_request(&client(), &server.url("/mcp"))
		.header("Origin", "https://evil.example")
		.send()
		.await
		.expect("response");
	assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn foreign_host_is_refused() {
	let server = start_server().await;
	let response = discover_request(&client(), &server.url("/mcp"))
		.header("Host", "evil.example")
		.send()
		.await
		.expect("response");
	assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn request_without_origin_passes_the_origin_check() {
	let server = start_server().await;
	let response = discover_request(&client(), &server.url("/mcp"))
		.send()
		.await
		.expect("response");
	assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn a_body_above_the_limit_is_refused_with_413() {
	let server = start_server().await;
	let response = discover_request(&client(), &server.url("/mcp"))
		.body(vec![b' '; MAX_BODY_BYTES + 1])
		.send()
		.await
		.expect("response");
	assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn a_request_whose_body_stalls_is_cut_off() {
	let server = start_server().await;
	// Headers that rmcp accepts announce a body of 100 bytes, and one byte of it follows.
	let request = format!(
		"POST /mcp HTTP/1.1\r\nHost: {}\r\nAccept: {ACCEPT}\r\nContent-Type: application/json\r\nContent-Length: 100\r\n\r\n{{",
		server.addr
	);
	let response = exchange_raw(server.addr, &request).await;
	assert!(response.starts_with("HTTP/1.1 408 "), "{response}");
}

#[tokio::test]
async fn a_connection_whose_headers_stall_is_closed() {
	let server = start_server().await;
	let response = exchange_raw(server.addr, "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\n").await;
	assert!(response.is_empty(), "{response}");
}

#[tokio::test]
async fn an_open_stream_outlives_the_receive_timeout() {
	let server = start_server().await;
	let mut stream = open_stream(&client(), &server.url("/mcp")).await;
	let ended = tokio::time::timeout(2 * Duration::from_millis(RECEIVE_TIMEOUT_MS), async {
		// The stream ends with `None`, or fails when the connection drops.
		while let Ok(Some(_)) = stream.chunk().await {}
	})
	.await;
	assert!(
		ended.is_err(),
		"the stream ended within twice the receive timeout"
	);
}

#[tokio::test]
async fn health_answers_with_the_version() {
	let server = start_server().await;
	let response = client()
		.get(server.url("/health"))
		.send()
		.await
		.expect("response");
	assert_eq!(response.status(), StatusCode::OK);
	assert_eq!(response.text().await.expect("body"), VERSION);
}

#[tokio::test]
async fn healthcheck_succeeds_while_the_server_is_up() {
	let server = start_server().await;
	let directory = tempfile::tempdir().expect("temporary directory");
	let config = write_config(directory.path(), server.addr, free_address());
	let status = within(
		"healthcheck",
		Command::new(env!("CARGO_BIN_EXE_location-mcp"))
			.arg("healthcheck")
			.arg("--config")
			.arg(&config)
			.status(),
	)
	.await
	.expect("run healthcheck");
	assert!(status.success(), "{status}");
}

#[tokio::test]
async fn healthcheck_fails_when_nothing_listens() {
	let directory = tempfile::tempdir().expect("temporary directory");
	let config = write_config(directory.path(), free_address(), free_address());
	let status = within(
		"healthcheck",
		Command::new(env!("CARGO_BIN_EXE_location-mcp"))
			.arg("healthcheck")
			.arg("--config")
			.arg(&config)
			.status(),
	)
	.await
	.expect("run healthcheck");
	assert!(!status.success(), "{status}");
}

#[tokio::test]
async fn shutdown_closes_an_open_stream_within_the_grace_period() {
	let server = start_server().await;
	let mut stream = open_stream(&client(), &server.url("/mcp")).await;

	server.shutdown.cancel();
	let grace = Duration::from_millis(GRACE_MS);
	tokio::time::timeout(grace / 2, async {
		// The stream ends with `None`, or fails when the connection drops.
		while let Ok(Some(_)) = stream.chunk().await {}
	})
	.await
	.expect("the stream closes well within the grace period, not by the forced stop");
	let result = tokio::time::timeout(grace, server.task)
		.await
		.expect("the server stops within the grace period")
		.expect("server task");
	assert!(result.is_ok(), "{result:?}");
}

#[tokio::test]
async fn bind_failure_names_the_address() {
	let occupied = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
	let address = occupied.local_addr().expect("local address");
	let directory = tempfile::tempdir().expect("temporary directory");
	let config = write_config(directory.path(), address, free_address());
	let output = within(
		"serve",
		Command::new(env!("CARGO_BIN_EXE_location-mcp"))
			.args(["serve", "--transport", "http", "--config"])
			.arg(&config)
			.output(),
	)
	.await
	.expect("run location-mcp");
	assert!(!output.status.success(), "{}", output.status);
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert!(stderr.contains(&format!("binding {address}")), "{stderr}");
}
