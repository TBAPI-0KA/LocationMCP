## Context

The client is the first consumer of the service's contract from Rust. The umbrella fixes its place: DTOs, the `LocationService` trait with its HTTP implementation, and `EventFeed`, in `location-client`, so `location-mcp-server` depends on traits and never on reqwest. This change decides how the crate is built and how it is tested against a real service.

## Decisions

### Crate and DTOs

`location-client` joins the workspace. Its DTOs derive serde with camelCase names and live in modules that follow the contracts: coordinates, conversions, measurements, places, jobs, problems, events. They are plain data, tested directly.

- Frames are an enum (`llh`, `ecef`, `enu`); LLH, ECEF and ENU points are structs. A converted point is an untagged enum, since the service's reply carries no tag.
- Single and batch conversion requests carry `from`, `to`, `origin` and `point` or `points` as the service's strict schemas define them. The point or points and their frame are one value, `SourcePoint` or `SourcePoints`: an enum tagged with `from` and flattened into the request, so `from` cannot disagree with the members. `origin` is an optional member: the service enforces that it is present when either frame is `enu`, and the client does not repeat the rule.
- Optional members are skipped when absent, so requests carry only what the caller set.
- `PlacePatch` distinguishes an absent `description` from a null one: the member is `Option<Option<String>>` with `skip_serializing_if = "Option::is_none"`, so `None` omits it, `Some(None)` sends `null` and removes the description, and `Some(Some(text))` sets it.
- Page types carry `items` and an opaque `next_cursor`; the client never decodes a cursor. Nearby results pair a place with its distance.
- Responses ignore unknown members. Requests are built from typed values, so they cannot carry any.
- Requests derive `Serialize` only. Replies and the values both sides share (frames, points, statuses) derive `Serialize` and `Deserialize`, so later changes can return them as structured content; problem details derive `Deserialize` only.
- Problem details keep `type` as `problem_type`; each validation item has its `detail` and an `ErrorLocation`, either `Pointer` or `Parameter`. The problem types are constants of the `problems` module.

### The service trait

`LocationService` has one async method per endpoint the MCP server uses: `convert`, `distance`, `destination`, `area`, `list_places(limit, cursor)`, `get_place`, `create_place`, `update_place`, `delete_place`, `nearby_places`, `submit_batch`, `get_job`, `job_result` and `cancel_job`. Each returns `Result<T, ServiceError>`. Resource ids are `&str`: the service validates them, so a malformed id comes back as a validation problem; `.` and `..`, which cannot be one path segment, come back as a 404 problem without a request. The cursor of `list_places` is an owned `Option<String>`: mockall cannot mock an `Option<&str>` argument without an explicit lifetime, and the code it generates for one fails Clippy. `async-trait` makes the trait object-safe, so consumers hold `Arc<dyn LocationService>`. With the `mocks` feature, mockall derives `MockLocationService`.

### HTTP implementation

`HttpLocationService` wraps one `reqwest::Client` built with the configured per-request timeout and a connect-timeout constant (2 s). `HttpClientConfig` holds the base URL (`reqwest::Url`) and the request timeout; the binary fills it from its `[service]` section in the next change. `HttpLocationService::new` and `HttpEventConnector::new` fail with `HttpClientError` when the URL cannot carry a path or reqwest cannot build its client. Neither client uses a proxy, whatever the environment says. reqwest runs without TLS: the service is plain HTTP on loopback or on the Compose network. Ids are percent-encoded when they are appended to a path, through `Url::path_segments_mut`, so an id cannot add segments. That API drops `.` and `..` segments, as URL paths resolve them away, so `update_place("..")` would send `PATCH /api/v1/places`: a path with either segment is answered without a request as the service answers an unknown id, a `Problem` with status 404 and type `about:blank`, which callers map like any 404. No resource has either id.

### Errors

`ServiceError` has four variants:

- `Problem`: a reply with an error status whose body parses as a problem document, kept with `type`, `title`, `status`, `detail`, `errors` (each with `detail` and either `pointer` or `parameter`) and `jobStatus`. An error status whose body is not a problem document becomes a `Problem` built from the status alone, with type `about:blank`.
- `Unavailable`: connection refused or reset, name resolution failure.
- `Timeout`: the request exceeded its timeout. A connect timeout leaves the service unreached and counts as `Unavailable`.
- `UnexpectedResponse`: a success status whose body is not the expected JSON.

Display texts are fixed sentences. They hold no URL, no status line and no body, so a caller that logs or relays an error leaks nothing; reqwest's own error, which carries the URL, is dropped, and only the classification is kept. The mapping is one private function over the status and the body bytes, reached in the unit tests through the public conversion of a response, `read_reply(reqwest::Response)`: the JSON value of a success, or the error. A 204 reads as JSON `null`, which `()` accepts, so `delete_place` goes through the same conversion. The unit tests build replies in memory with the `http` crate.

### Event feed

`EventFeed` has one synchronous method, `subscribe()`, returning a `FeedSubscription`: a receiver of `FeedSignal`s over a `tokio::sync::broadcast` channel. Its constructor is public, so a test drives a `MockEventFeed` from a channel of its own, and its `recv()` returns `None` once the follower has stopped. A signal is one of:

- `Event`: the numeric `id`, the type and the payload, typed for the seven data types.
- `Reset`: the service sent `reset`, the follower could not resume after a drop, an event could not be decoded (a payload that does not match its type, or an id that is not a number), or a subscriber lagged behind the broadcast buffer. A subscriber must refetch what it holds. Events of a type the client does not know are skipped.
- `Connected` and `Disconnected`.

The follower is one Tokio task per process, started by `EventFollower::spawn` with its `EventConnector` and a cancellation token, and it returns the `EventFollower`, which implements `EventFeed`. However many subscribers there are, the service sees one connection. The broadcast capacity is 1024 signals. A receiver that falls behind gets `RecvError::Lagged`; the feed's receiver wrapper turns that into a `Reset` signal, so every consumer handles lost events the same way.

The loop:

1. Open the stream through the `EventConnector` trait, with `Last-Event-ID` when an id is known.
2. Emit `Connected`, and `Reset` when this is a reconnect without an id, then parse the SSE stream with `eventsource-stream` over reqwest's byte stream. Each event updates the last id and is broadcast; a `reset` event is broadcast as `Reset`.
3. When the stream ends or fails, emit `Disconnected`, wait for the backoff and go to 1.
4. If nothing arrives for 45 s, neither an event nor a heartbeat comment, the connection counts as stalled and is dropped, and the loop continues as in 3. With its shipped configuration the service sends a heartbeat comment at once and then at least every 15 s, and it refuses at startup, naming the reason, an `idle_timeout_ms` of 90000 or more, so that its heartbeat, at half the idle timeout, always comes within the stall timeout. The rule is a `service-runtime` delta of this change.

`eventsource-stream` does not surface comments, so the byte stream is wrapped to reset the stall timer on any received chunk, not only on parsed events.

Backoff doubles from 500 ms to a cap of 30 s and starts again after a connection that delivered data. When the service cannot continue from the id the client sends, it starts the stream with `reset`, and the follower passes that on. A first connection has no id and sees only live events. A reconnect after a restart of the service carries an id the new instance can still continue from, because event ids keep increasing across restarts.

`EventConnector` is the seam: `connect(last_event_id)` returns a stream of byte chunks or a `ServiceError`. `HttpEventConnector` implements it with reqwest, with the connect timeout and no total timeout, since the stream is long-lived. The unit tests supply `MockEventConnector` and run the loop under paused Tokio time, so backoff and stall timings cost no real time.

Constants: `RECONNECT_BACKOFF_INITIAL` 500 ms, `RECONNECT_BACKOFF_MAX` 30 s, `STALL_TIMEOUT` 45 s, `BROADCAST_CAPACITY` 1024, `CONNECT_TIMEOUT` 2 s.

### Test infrastructure

The `mcp` suite's integration group needs a real service. `mcp_integration` in `scripts/lib/test-mcp.sh`:

1. calls `require_test_database`;
2. checks for `bun` and installs the workspace like the service suite does;
3. fails naming port 43263 when it is taken or reserved, and otherwise starts the service in the background with `bun src/main.ts --config ../../../config/location-service.mcp-test.toml` in `service/apps/location-service`, its output redirected to a temporary file. It runs the entry point rather than the package script, so that one process runs the service;
4. waits for `/health/ready` on 127.0.0.1:43263 with a deadline, and fails with the service's output when it never answers or exits early;
5. runs `cargo test --workspace --test integration --locked`;
6. stops the service when the function ends, whatever the outcome: with a signal on Linux and macOS, and with `taskkill /T` on Windows, where `bun` can be a launcher shim that runs the service as its child.

`is_windows`, `port_is_listening` and `port_is_excluded` move from `scripts/up.sh` to `scripts/lib/common.sh`, since both scripts use them.

`config/location-service.mcp-test.toml` is the existing test configuration on port 43263 with `max_points` 100, `point_delay_ms` 2, `progress_interval_ms` 20 and the log level `warn`, so that a failed start leaves its reason in the output: a batch of 100 points takes about 200 ms, so progress events appear and a cancellation can land mid-job. The service's own integration tests keep `location-service.test.toml`.

Suites run one after another, so the MCP tests and the service's tests share `location_test` only in sequence. The MCP tests never assume an empty database: every place name carries a unique suffix.

### Tests

- Unit (`tests/unit`): problem mapping from status and body; the DTO JSON shapes (camelCase, absent optional members, patch `null`); the follower loop with a mocked connector under paused time: resume with the last id, backoff growth and its cap, a stall followed by a reconnect, `reset` delivered as `Reset`, and a lagging subscriber receiving `Reset`.
- Integration (`tests/integration`) against 127.0.0.1:43263: a round trip for every `LocationService` method; a validation problem with pointers, a 404 and a 409 for a taken name; `.` and `..` ids of the place and job methods answered as not found without a request; a batch submitted, followed through the feed to `job.completed`, and its result read; a cancelled job; reconnecting with an earlier `Last-Event-ID` replays the later events, and an id the service cannot continue from yields `Reset`.

## Dependencies

| Crate | Why |
|---|---|
| `reqwest`, features `json`, `query` and `stream` | JSON bodies and query strings for the REST calls, and the byte stream of the event feed; still no TLS |
| `bytes` | The chunk type of the event feed's byte stream, as reqwest yields it |
| `eventsource-stream` | Parses the service's server-sent events from reqwest's byte stream |
| `futures` | Stream combinators over the byte stream |
| `async-trait` | Async methods in `LocationService` and `EventConnector`, usable as `Arc<dyn …>` |
| `tokio`, feature `sync` | The broadcast channel; the `test-util` feature in dev-dependencies pauses time in the follower's tests |
| `mockall` | Mocks derived from the traits, behind the crate's `mocks` feature and in its dev-dependencies |
| `http` (dev) | Builds replies in memory for the unit tests of `read_reply` |

`serde`, `serde_json`, `thiserror`, `tokio-util` and `tracing` are already in the workspace.

## Risks

- [The service's event stream changes shape] → the integration tests follow it against the real service, so a contract change fails them.
- [The follower sits silent behind a half-open connection] → the 45 s stall timer reconnects, and subscribers see `Disconnected` and `Connected`.
- [The MCP integration group now depends on Bun and a free port 43263] → the script fails fast naming the missing tool or the busy port, and `docs/development.md` lists the prerequisites.
- [Integration tests share the database with other suites] → suites run in sequence, and unique name suffixes keep the tests independent of what is in the tables.
