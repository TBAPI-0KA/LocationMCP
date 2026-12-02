## Context

The umbrella fixes the cross-cutting decisions this change builds on: the tool names and annotations, the error policy, the cache hints, the configuration sections, `.mcp.json`, and the test policy. This change decides how the nine tools are declared, validated and mapped, and how the binary wires the client in.

## Decisions

### Tool registration

Each tool is a `ToolRoute` in a `ToolRouter<LocationMcpServer>`, built by one function per tool group in `location-mcp-server`: `router` in `tools/geodesy.rs` (conversion and measurements) and in `tools/places.rs`. `LocationMcpServer::new(version, &service)` adds the two routers and keeps the result behind an `Arc`, so the per-request clones share it. The handler implements `list_tools` and `call_tool` by hand and delegates to the router, as the umbrella decides.

A tool is a `Definition` — a small struct with its name, title, description and `Effect` (`Reads`, `Creates` or `Changes`, which fixes the annotations) — and a handler: a public async function that takes an `Arc<dyn LocationService>` and the tool's argument struct, and returns its output type or a `ToolFailure`. `tools/mod.rs` holds what the groups share: `route` turns a definition and a handler into the `ToolRoute`, with a closure that holds its own clone of the `Arc<dyn LocationService>`, decodes the arguments, runs the handler and answers. The handlers are the unit tests' entry points, since a `RequestContext` cannot be built outside rmcp.

Input and output types are Rust structs deriving `serde` and `schemars::JsonSchema`. `route` builds the `Tool` with `with_input_schema` and `with_output_schema` from the handler's own argument and output types, so the schema a client sees and the type the handler reads cannot drift apart.

### Input schemas

Each input schema is an object schema with `additionalProperties: false` and no `anyOf`, `oneOf` or `allOf` at its root, since Claude Code flattens those. The shapes:

- `convert_coordinates`: `from` and `to` (enum `llh`, `ecef`, `enu`), `point`, and `origin`, an LLH point. `point` is an object whose members follow `from`: `latitude`, `longitude` and `height` for LLH, `x`, `y` and `z` for ECEF, `east`, `north` and `up` for ENU. Its schema is an `anyOf` of the three shapes inside the `point` property, never at the root.
- `measure_distance`: `from` and `to` (LLH points) and `method`, `geodesic` by default, `haversine` or `chord`.
- `find_destination`: `origin` (LLH), `azimuth` and `distance`.
- `measure_area`: `vertices`, an array of at least three LLH points.
- `list_places`: `limit` (1 to 100, default 50) and `cursor`.
- `find_nearby_places`: `latitude`, `longitude`, `radius` in meters (up to 21,000,000, a little above the longest geodesic) and `limit`.
- `create_place`: `name`, `latitude`, `longitude`, and optional `height`, `description` and `tags`.
- `update_place`: `id` and optional `name`, `description`, `latitude`, `longitude`, `height` and `tags`; a null `description` removes it.
- `delete_place`: `id`.

An LLH `height` is optional and defaults to 0. Numeric ranges (latitude in [-90, 90], and so on) appear in the schemas as `minimum` and `maximum` and in the descriptions, for the model's benefit; the service stays the authority that enforces them. Open bounds use `exclusiveMinimum` (`radius`) and `exclusiveMaximum` (`azimuth`). String lengths and tag counts appear in the descriptions only, since the service trims a name before measuring it. A field's doc comment is its schema description, so each fits one line. The `description` of `update_place` carries no `default`: absent and null differ there.

### Argument errors

A model corrects its call from a tool result, not from a protocol error, so the specification reports arguments it can fix as results with `isError`, and only an unknown tool name is `-32602`.

The route closures take the raw arguments object and deserialize it themselves with `serde_path_to_error`, in one private function, `decode`, of `tools/mod.rs`. That way a failure names the member: serde's own message, which rmcp's `Parameters` passes on, omits the path of a value of the wrong type. The text is the path and serde's message, `azimuth: invalid type: string "north", expected f64`; a missing or unknown member at the root is named by serde's message alone. A missing required member, an unknown member, a wrong type and an unknown enum value become an `isError` result naming the member, and the service is not called. Values the types accept but the service or the tool's own rules reject are `isError` results too: an out-of-range latitude reaches the service and comes back as a validation line.

### The `point` of `convert_coordinates`

`point` deserializes as a map of numbers, `PointMembers`, and is checked against `from` in the tool: the members must be exactly those of the frame, which the map is read into with serde's `MapDeserializer` and the frame's strict argument struct. `PointMembers` implements `JsonSchema` by hand, as an inline `anyOf` of those three structs' schemas. A mismatch is an `isError` result that names the expected members — for `from: "ecef"`, `x, y and z` — and the service is not called. The same holds for an absent `origin` when `from` or `to` is `enu`: the tool answers with an `isError` result naming `origin`, without calling the service. A later change replaces that answer with a question, so both checks live in one private function of the tool that builds the service request.

### Structured output

Every tool returns `Json<T>`, so a result carries `structuredContent` that conforms to the declared `outputSchema`, plus the same JSON as text for hosts that read only content. The output types:

- `convert_coordinates`: `point`, an LLH, ECEF or ENU point by `to`.
- `measure_distance`: `distance` in meters, `method`, and the `initialAzimuth` and `finalAzimuth` the service reports, absent when it sends none.
- `find_destination`: `point` and `finalAzimuth`.
- `measure_area`: `area` in square meters and `perimeter` in meters.
- `list_places`: `items` and, when more follow, `nextCursor`. The cursor is passed through unchanged; the server never decodes it.
- `find_nearby_places`: `items`, each a `place` and its `distance` in meters, nearest first.
- `create_place`, `update_place` and `delete_place`: the place; `delete_place` returns it as it was.

Errors carry text only. Output types reuse the client's DTOs where their JSON is already the right shape, so no mapping layer sits between them: every output type above is one. To serve as output types they derive `schemars::JsonSchema` in `location-client` itself, on the schemars version rmcp uses, together with the values they contain (`LlhPoint`, `EcefPoint`, `EnuPoint`, `ConvertedPoint`, `DistanceMethod`, `NearbyPlace`, `Place`) and `Frame`, which the arguments of `convert_coordinates` reuse like `DistanceMethod`. A DTO's doc comments become its schema's descriptions.

### Descriptions

Tool descriptions are written for a model and state what the arguments mean: the datum WGS 84, degrees for angles, meters for lengths and heights, azimuths clockwise from true north in [0, 360), and that ENU needs an origin. Titles are short: "Convert coordinates", "Measure distance", "Find destination", "Measure area", "List places", "Find nearby places", "Create place", "Update place", "Delete place". The annotations are the umbrella's table: all closed-world, the six reads read-only and idempotent, `create_place` neither destructive nor idempotent, `update_place` and `delete_place` destructive and idempotent.

### Error mapping

One function, `ToolFailure::service` in `tools/errors.rs`, maps a `ServiceError` to the text of an `isError` result, given the call's context, a `Subject` with the place id or name the call used. `ToolFailure` is the text of every failed call, its own checks and argument errors included:

- A validation problem becomes one line per invalid item, `<path>: <detail>`. The service's JSON Pointer `#/point/latitude` becomes the argument path `point.latitude`; array indexes become `vertices[0].latitude`; a `parameter` item uses its name as it is. The mapping is by the structure of the problem, not by string matching on its text.
- A 404 becomes "No place with id `<id>`." and a 409 of type place-name-taken becomes "A place named `<name>` already exists.", the name taken from the call's arguments. Without an id or a name in the call, either is an unexpected response.
- A validation pointer to the whole body, `#`, leaves the detail without a path.
- `Unavailable` and `Timeout` become one fixed sentence: "The location service is unavailable. Try again shortly."
- Any other problem, and an unexpected response, become "The location service returned an unexpected response."

No text carries a URL, a status line or a body. The service's own detail text appears only inside validation lines.

### Both eras

The tools behave the same on both eras. On 2026-07-28 rmcp adds `resultType` and its cache hints to results; legacy clients get neither. The tool code never branches on the era. `tools/list` on 2026-07-28 carries `ttlMs` 300000 and `cacheScope` public, set where the handler builds the listing result; `server/discover` carries the same through an override of `discover`.

### Instructions

`SERVER_INSTRUCTIONS` is rewritten to state the conventions — WGS 84, degrees, meters, azimuth, the ENU origin — and when to use which tool: conversion between frames, distance between two points, a destination from a bearing, an area of a polygon, saved places and nearby search. It stays well under Claude Code's 4,096-character limit, which the integration tests assert, and it is identical in both eras because `get_info` is the only source of it.

### Composition root

`config.rs` gains `ServiceConfig` with `url` and `request_timeout_ms`, both required like every other key, validated at startup: the URL must be an `http` URL and the timeout positive. The shipped files carry `http://127.0.0.1:43260` (local) and `http://location-service:43260` (docker), and a timeout of 10000 ms.

The URL is a `url::Url` read by serde, so a value that does not parse is rejected with its key by the TOML parser, and the scheme and the timeout are checked after parsing like `http.allowed_hosts`.

`cli.rs`, where `serve` composes the process, builds `HttpLocationService` from it and passes it as `&Arc<dyn LocationService>` through `stdio::serve` or `http::router` to `LocationMcpServer::new(version, &service)`. Building the client opens no connection, so the server starts and serves whether or not the service is up; each tool call then answers the fixed unavailable sentence until the service answers.

### Claude Code configuration

`.mcp.json` at the repository root, indented with tabs:

- `location`: `{"type": "http", "url": "http://127.0.0.1:43261/mcp"}`.
- `location-stdio`: `{"command": "deploy/location-mcp", "args": ["serve", "--transport", "stdio", "--config", "deploy/location-mcp.local.toml"]}`.

Relative paths resolve against the directory Claude Code was launched from, so it is started from the repository root. `deploy/location-mcp.local.toml`, copied from `config/` by `scripts/build.sh`, points at the service on `127.0.0.1:43260`, which `scripts/up.sh` publishes.

On Windows, Claude Code resolves `deploy/location-mcp` to `location-mcp.exe`, as a run from the repository root showed in both protocol eras, so the one `.mcp.json` serves every platform.

`docs/development.md` gains a section on using the server from Claude Code: starting the stack, approving the project servers, `/mcp`, trying the tools, and choosing the protocol era with `MCP_PROTOCOL_NEGOTIATION=legacy` for 2025-11-25.

### Tests

- Unit (`tests/unit`): each tool's handler against a `MockLocationService`, with arguments read from JSON as a client sends them — argument mapping to the service request, the output, the `point` and `origin` checks, and the error texts for every `ServiceError` variant; the pointer-to-path mapping; configuration parsing with and without `[service]`; the schemas the client's DTOs derive.
- Integration (`tests/integration`):
	- An rmcp client over the in-process duplex transport, once with `Discover` for 2026-07-28 and once with `Initialize` for 2025-11-25, the service mocked: `tools/list`, each tool, the `isError` paths — argument errors included — and the protocol errors; `resultType` present on one era and absent on the other; the cache hints of `tools/list` and `server/discover`.
	- An HTTP-level stateless `tools/call` on an ephemeral port, through the real HTTP client: unavailable while nothing listens at the service's address, then answered once a stub service listens there.
	- The binary over stdio with a configuration whose service is down: discovery and the listing answer, a tool call answers the unavailable sentence.
	- An insta snapshot of the tool listing: names, titles, descriptions, input and output schemas and annotations.
	- The instructions' length and their equality in both eras.
- The handler's constructor changes, so the stage 1 tests that build it are updated to pass a mocked service.

The tests use `MockLocationService` throughout: its `returning` closures answer every call of a test, so the trait keeps a single test double and no hand-written stub is needed.

## Dependencies

| Crate | Why |
|---|---|
| `schemars` 1.2.3 | Derives the input and output schemas from the argument and result types. rmcp's `server` feature already pulls it in; the server and client crates name it too so the derive resolves, on the version rmcp uses, through `[workspace.dependencies]` |
| `serde_path_to_error` | Names the member in a deserialization failure, which serde's own message omits for a value of the wrong type |
| `url`, feature `serde` | Reads `[service] url` as a `Url` straight from the TOML file; reqwest's `Url` is this crate's type, already in the tree without serde |
| `insta`, feature `json` (dev) | Snapshot of the tool listing |
| `location-client`, feature `mocks` (dev) | `MockLocationService` for the unit and integration tests of the server and binary crates |

`serde` and `serde_json` join the server crate's dependencies, and `location-client` the binary's; all are already in the workspace.

## Risks

- [Claude Code flattens `anyOf` in input schemas and ignores the `point` alternatives] → `anyOf` sits inside the `point` property only, the description names the members per frame, and a mismatch answers with the expected members.
- [A model sends an out-of-range value the schema declares] → the service validates and its problem becomes an `isError` line naming the argument path, which the model can correct.
- [The tool listing drifts without anyone noticing] → the insta snapshot fails on any change to names, descriptions, schemas or annotations.
