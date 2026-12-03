# Architecture

How Location MCP is built and why, for someone reviewing the design. What the server offers over MCP, feature by feature, is in [mcp-features.md](mcp-features.md); how to build, run and test it is in [development.md](development.md); [README.md](../README.md) says what the prototype is.

## Components

A Rust MCP server stands in front of a Bun/TypeScript location service that owns the data in PostgreSQL. The MCP side is the point of the project; the service stays plain REST.

```mermaid
flowchart LR
	host["MCP host<br/>(Claude Code, demo host, MCPJam)"]
	subgraph server["location-mcp (Rust)"]
		stdio["stdio transport"]
		http["Streamable HTTP<br/>127.0.0.1:43261/mcp"]
		handler["LocationMcpServer<br/>tools, resources, prompts, tasks"]
		hub["SubscriptionHub"]
		feed["EventFeed<br/>one follower"]
	end
	subgraph service["location-service (Bun)"]
		rest["REST /api/v1<br/>127.0.0.1:43260"]
		bus["EventBus<br/>GET /api/v1/events"]
		jobs["JobRunner"]
	end
	db[("PostgreSQL<br/>127.0.0.1:43262")]
	host -- "child process" --> stdio
	host -- "HTTP" --> http
	stdio --> handler
	http --> handler
	handler -- "LocationService (HTTP)" --> rest
	rest --> db
	jobs --> db
	rest --> jobs
	jobs --> bus
	rest --> bus
	bus -- "server-sent events" --> feed
	feed -- "signals" --> hub
	feed -- "job events" --> handler
	hub -- "change notifications" --> host
```

The server has no state of its own that matters beyond a request: places and jobs live in the service, and the server reaches them only through the service's REST API and its event stream. That is what lets the server run as a stdio child process of a host, as a container, or both at once against the same service. The server starts without the service and answers that it is unavailable until it is up; the event follower connects in the background and retries.

The map view is not a component at run time. It is a document built into the server's binary (see [The map view](#the-map-view)).

## Crates and seams

The Cargo workspace in `mcp/` has three crates. Every dependency between parts goes through a trait, and one function wires them.

| Crate | Holds | Traits |
| ----- | ----- | ------ |
| [`location-client`](../mcp/crates/location-client/src/lib.rs) | DTOs mirroring `@location-mcp/contracts`, the REST client, the follower of the event stream | `LocationService` (one method per endpoint), `EventFeed`, `EventConnector` |
| [`location-mcp-server`](../mcp/crates/location-mcp-server/src/lib.rs) | The MCP surface: `LocationMcpServer`, tools, resources, prompts, batch jobs, questions, subscriptions, deprecated features | `JobWatcher`, `FileAccess`, `ClientAsker`, `SubscriptionHub`, `NotificationTarget`, `LogSink`, `ClientRoots`, `Sampler` |
| [`location-mcp`](../mcp/crates/location-mcp/src/main.rs) | The binary: command line, configuration, the two transports, the composition root | none |

The server crate depends on the client's traits and on its own, never on `reqwest`. A crate that defines traits has a `mocks` feature that derives a mockall mock of each, and its test targets turn it on, so each trait has exactly one mock. Where rmcp provides the other end, the trait is implemented on rmcp's peer: `ClientAsker`, `LogSink`, `ClientRoots` and `Sampler` for `Peer<RoleServer>`, and `NotificationTarget` for the peer and for a `subscriptions/listen` sink. The traits are what make the protocol logic testable without a client, a socket or a service.

The composition root is `Cli::run` in [`cli.rs`](../mcp/crates/location-mcp/src/cli.rs). In order, it:

1. loads the TOML file named by `--config` (required, strict about unknown and missing keys, with no environment variables);
2. builds `HttpLocationService`, which opens no connection;
3. starts the one `EventFollower` on the service's event stream;
4. builds the `InMemorySubscriptionHub` and starts the `EventRelay` that feeds it from the follower;
5. builds `Batches`: `FsFileAccess` over the allowed directories and `FeedJobWatcher` over the service and the follower;
6. builds `RequestStates` from `[request_state] key`, or from 32 random bytes;
7. builds `LocationMcpServer` and hands it to `stdio::serve` or `http::serve`.

The handler is `Clone`. A clone shares what is behind `Arc`s (the service client, the hub, the file access, the state codec) and starts without a legacy session, since each clone serves another session or another stateless request.

The service has the same shape: an Awilix container in [`container.ts`](../service/apps/location-service/src/container.ts) registers each class under an interface (`IPlaceService`, `IJobRunner`, `IEventBus` and the rest) and is the only place that knows which implementation backs which name. Hono with `@hono/zod-openapi` serves the routes, and TypeORM reaches PostgreSQL through repositories.

## A tool call, from host to database

`create_place` over Streamable HTTP, on either protocol era:

1. The host posts a JSON-RPC `tools/call` to `/mcp`. The transport layer in [`http.rs`](../mcp/crates/location-mcp/src/http.rs) first checks `Host` and `Origin` against the configured allowlists, then receives the whole body within the size and time limits (413 and 408 otherwise), and hands it to rmcp.
2. rmcp decodes the request and calls `LocationMcpServer::call_tool`. For a request of an earlier revision it records the call in the legacy session's log and puts the session state in the call's context.
3. The tool router finds the route. [`tools/mod.rs`](../mcp/crates/location-mcp-server/src/tools/mod.rs) builds every route the same way from a `Definition` (name, description, annotations) and the handler's argument and output types, so the schema a client sees and the type the handler reads cannot drift apart. The arguments are deserialized with `serde_path_to_error`, and a failure answers with an `isError` result that names the argument.
4. The handler calls `LocationService::create_place`. `HttpLocationService` posts to `/api/v1/places` with a request timeout. For a legacy call the service is wrapped in `ReportingService`, which tells the session's log about outages and place changes.
5. In the service, the Zod schema of the route validates the body at the boundary, and `PlaceService` hands it to `PlaceRepository`, which writes through TypeORM with bound parameters. The service publishes `place.created` on the event bus once the row is stored, and answers 201 with the place.
6. The client maps the answer or the problem document (RFC 9457) to a `Place` or a `ServiceError`. A problem becomes a sentence naming the argument or the place, an unreachable service a fixed message: nothing of URLs, status lines or stack traces reaches the host.
7. The result carries the place as structured content, the same as text, and a `resource_link` to `location://places/{id}`. The tool's `_meta.ui.resourceUri` tells a host that renders MCP Apps which view to show it in.

Read tools take the same path with a `GET`. A tool that may need to ask the user (an ENU conversion without an origin, the confirmation of a deletion) uses `asking_route`, and the question is asked as the next section describes.

## Protocol eras

One handler serves both revisions. A request is modern when `context.protocol_version()` is 2026-07-28 or later, and legacy otherwise; rmcp negotiates the revision (`server/discover` for 2026-07-28, `initialize` for earlier ones) and strips from results what an earlier revision does not know.

| | 2026-07-28 | 2025-11-25 |
| - | ---------- | ---------- |
| Between requests | nothing in the server's memory; HTTP is stateless and rmcp calls the handler factory per request | a session per client, kept by rmcp's `LocalSessionManager`, with one handler instance per session |
| A question | `input_required` result; the client retries with `inputResponses` and the sealed `requestState` | `elicitation/create` to the client during the call |
| A batch job | a task of the Tasks extension whose id is the job's, when the client declares it; otherwise the call, with progress | the call, with progress notifications; never a task |
| Change notifications | `subscriptions/listen` stream | `resources/subscribe` per session; list changes from the handshake on |
| Sampling, roots, logging | not offered | offered, marked deprecated in the code and in the documents |
| Caching hints | `ttlMs` and `cacheScope` on listings and reads | not sent |

**2026-07-28 keeps nothing.** The two things a request could need from an earlier one are carried by the client or kept by the service:

- A question is asked by returning an `input_required` result. Its `requestState` is sealed by `RequestStates` with HMAC-SHA256 through rmcp's `RequestStateCodec`: it holds only the name of the question's flow, is bound to the tool and to a SHA-256 digest of the call's arguments in canonical JSON, and opens for 10 minutes (`STATE_TTL`). A state altered, expired, sealed for another call or by a process with another key does not open, and the question is asked again. Without `[request_state] key`, each process seals with a key of its own, so the states of one process open nowhere else; processes that share the key accept each other's.
- A task is a job. [`batch/task.rs`](../mcp/crates/location-mcp-server/src/batch/task.rs) maps the service's job to a task on every `tasks/get`: the task id is the job id, the status comes from the service, and a finished job's result comes from `GET /api/v1/jobs/{id}/result`. A task therefore outlives a restart of the server, has no time to live, and `tasks/cancel` is `DELETE /api/v1/jobs/{id}`. A job that failed is a completed task with an `isError` result, since the extension keeps `failed` for protocol errors.

**2025-11-25 keeps a session**, and the session is what the deprecated features need. `SessionState` holds the log (the level the client set with `logging/setLevel`) and the roots the client declared; the session's entry in the hub holds it, and `call_tool` puts it in the call's context. The same entry holds the URIs the session subscribed to. When the instance that registered the session is dropped, which rmcp does when the session ends, the entry leaves the hub. `describe_place`, which asks the client's model for a description through `Sampler`, is listed only to a legacy client that declared sampling.

`Questioner` is the one place that knows how each era asks. A client that declares no form elicitation is not asked, and each flow has its documented fallback.

## The event stream

The service's `EventBus` numbers every change to a place or a job and publishes it to the subscribers of `GET /api/v1/events`, as server-sent events. Ids start at the process start time in microseconds, so they keep increasing across restarts. The bus buffers the latest 1000 events, so a client that reconnects with `Last-Event-ID` gets what it missed, or a `reset` when the buffer cannot continue from that id, and it drops a subscriber that falls more than 1000 events behind. The route sends a heartbeat comment at half the idle timeout.

The server follows that stream once per process, whatever the number of clients:

- `EventFollower` opens the stream through `EventConnector`, reconnects with the last id it received (500 ms backoff, doubling up to 30 s), counts a connection that delivers nothing for 45 s as lost, and fans out `FeedSignal`s (`Event`, `Reset`, `Connected`, `Disconnected`) over a broadcast channel of 1024. A connection without an id, the first one included, carries only live events, so the follower signals `Reset` right after its `Connected`. A subscriber that falls behind gets one `Reset` in place of what it lost.
- `EventRelay` is the one subscriber that turns signals into notifications through `SubscriptionHub`. A place update or deletion updates `location://places/{id}`, a creation or deletion changes the resource list, a job event updates `location://jobs/{id}`, and a completed job also `location://jobs/{id}/result`. A `Reset` changes the list and updates every URI anyone follows, since whatever a client holds may be stale.
- The hub holds every listener of both eras, the `subscriptions/listen` streams of 2026-07-28 clients and the sessions of earlier ones, behind `NotificationTarget`. It queues a notification for each recipient, so one slow client does not hold up the others, and bounds each delivery with a 5 s timeout (`DELIVERY_TIMEOUT`). A listener that fails or is late is dropped, and its stream ends so that the client listens again.
- `FeedJobWatcher`, the batch call's follower, is the other subscriber.

A connection that cannot resume, the first one included, costs notifications, never correctness: a client that missed some reads the resource again. A listener registered before the first connection therefore misses no change, and gets the reset's notifications once that connection opens, whether anything changed or not.

## A batch job, from submission to the last progress notification

A client of 2025-11-25, or of 2026-07-28 without the Tasks extension, calls `convert_file` with a progress token:

1. `file_request` resolves the origin (asking the user if an ENU frame needs one), then reads the file through `FileAccess` from the allowed directories, and builds a `BatchConversionRequest`.
2. `FeedJobWatcher::run` submits it with `POST /api/v1/conversions/batch`. The service stores a queued job, answers 202 and hands the id to `JobRunner`.
3. The watcher subscribes to the event feed, then reads the job, in that order, so that an event published between the two is not lost, and one published before the subscription is covered by the read.
4. `JobRunner` is a FIFO with a configured number of slots. It converts the points one by one and, whenever the progress interval has passed, writes `processed` to the row and publishes `job.progress`; it stores and publishes `job.completed` or `job.failed` at the end.
5. Each `job.progress` for the watched id reaches the watcher through the feed. When `processed` has grown, the watcher awaits the progress callback, which sends `notifications/progress` on the request's own stream with `processed` as progress, the job's total, and the message "Converted n of m points". The reported values strictly increase, so a repeated event or a poll that finds nothing new sends nothing.
6. While the feed is down, after a reset, and until its state is known, the watcher also reads the job every `[tasks] poll_interval_ms`; `Connected` and `Reset` trigger a read at once. An unreachable service is waited out, since the job goes on in the service.
7. When the job ends, the call answers: `result::completed` holds the job and, for at most 100 points, the converted points. A completed job's points are always at `location://jobs/{id}/result`. A failed or cancelled job becomes an `isError` result.

The last progress notification is therefore the last increase of `processed` before the end; completion is the response, not a notification. If the client cancels the call, the watcher cancels the job in the service (a job that already finished stays as it is) and the call ends as abandoned. A client of 2026-07-28 that declares the Tasks extension gets none of this: the call submits the job and answers with a task at once, and the client reads the job through `tasks/get`, whose status message carries the same "Converted n of m points" text.

## The map view

The map view is the one MCP Apps view the server offers, `ui://location-mcp/map`, with the MIME type `text/html;profile=mcp-app`. Every tool but `describe_place` points at it through `_meta.ui.resourceUri`; a host that does not render MCP Apps ignores that and shows the tool's ordinary result.

1. The view is a browser app in the Bun workspace, `service/apps/map-view`. It draws with Leaflet, computes geodesics and frame conversions with `@location-mcp/geodesy`, and talks to its host through the `App` class of `@modelcontextprotocol/ext-apps`.
2. [`build.ts`](../service/apps/map-view/build.ts) bundles it with `Bun.build` into one self-contained document, `artifacts/map-view/map.html`: script, styles and the land outline inline, and the license notices of what it bundles in a comment. The build fails if the document references anything but `data:` URLs, fragments and the tile host, or if it exceeds 1 MiB.
3. [`view.rs`](../mcp/crates/location-mcp-server/src/view.rs) embeds the file with `include_str!`. The binary, `deploy/` and the image carry the view without another file, and it changes only with the build, which is why its read carries the 300 s cache hint.
4. On `resources/read` of the URI, the server answers the document with `_meta.ui.csp.resourceDomains` naming `https://tile.openstreetmap.org`, the one domain the view loads from.

A cargo build without the document fails, naming the missing file, so `scripts/build.sh`, the Cargo steps of `scripts/test.sh` and the Bun stage of `mcp/Dockerfile` all build the view first. Reading the document from a configured path at run time would have added a file to the package, a configuration key, and a failure that shows only when a host opens the map.

The server never reads the client's declaration of the extension. One listing serves every client, results are unchanged, and the view reaches the server only through its host, as ordinary requests of whichever revision the host negotiated.

## Deployment

**Compose** ([`compose.yaml`](../compose.yaml)) runs three services, each published on 127.0.0.1 only:

| Service | Port | Image | Starts when |
| ------- | ---- | ----- | ----------- |
| `postgres` | 43262 | `postgres:19-alpine` | at once; a second database, `location_test`, is created by an init script |
| `location-service` | 43260 | built from `service/Dockerfile`: a Bun bundle on a distroless image, run as a non-root user | PostgreSQL is healthy |
| `location-mcp` | 43261 | built from `mcp/Dockerfile`: Bun stage for the view, Rust stage for the binary, distroless non-root | the service is healthy |

`scripts/up.sh` checks that the ports are free before it builds, stamps the images with `VERSION` and returns once all three are healthy. The service applies its TypeORM migrations at startup. The MCP container mounts `samples/` read-only at `/workspace/samples`, which is the one directory its configuration allows. Its configuration, `config/location-mcp.docker.toml`, reaches the service by its Compose name.

**The native package** exists for stdio hosts, which launch the server as a child process. `scripts/build.sh` builds the view, then `location-mcp` and the demo host `location-demo` in release mode, and assembles `deploy/`: the two binaries, `location-mcp.local.toml`, `location-demo.local.toml` and `VERSION`, which records the commit and the UTC build time. It fails if `deploy/` would hold sources, debug symbols or source maps. The service ships as an image only, so the packaged server calls the stack's service on 127.0.0.1:43260.

Both transports share one configuration format, and the same binary serves both: `serve --transport stdio|http`, plus `healthcheck`, which the image's `HEALTHCHECK` runs.

## Security baseline

The baseline is in `openspec/project.md`. How each point is met:

| Point | How |
| ----- | --- |
| Nothing listens beyond 127.0.0.1 on the host | Compose publishes as `127.0.0.1:port`; `config/*.local.toml` bind loopback; `up.sh` checks the ports; the end-to-end group checks that every published port is bound to loopback |
| `Origin` allowlist on HTTP | `http.allowed_origins` and `allowed_hosts` go to rmcp's `StreamableHttpServerConfig` with origin validation enforced, so an unlisted `Origin` and an unlisted `Host` both get 403; a malformed or missing `Host` gets 400. A request without `Origin` passes, since non-browser clients send none. There is no authorization, which the project excludes |
| Files only from allowed directories | `FsFileAccess` canonicalizes the path, so `..` and symlinks resolve before the check, and requires it to lie below an allowed root: `[files] roots`, plus the roots a legacy client declares. `max_bytes` bounds the read, again after reading, since the file may have grown; `max_points` bounds the parse |
| Input validated at the boundary | Every route of the service is declared with `@hono/zod-openapi`, so the Zod schemas of its body, query and path parameters validate the request and a failure answers a 400 problem listing each invalid field (the API reference page is the one static route); serde types and generated JSON schemas for every tool argument, with unknown members refused. Request bodies are limited (`max_body_bytes`) and received within `receive_timeout_ms` on the server, and limited by `bodyLimit` and an idle timeout in the service. Calls to the service have a timeout |
| No SQL from input | TypeORM repositories with bound parameters; `synchronize` is off and migrations are listed explicitly |
| Echoed state is sealed | `requestState` is HMAC-sealed, bound to the tool and the arguments, with a 10-minute lifetime; the key is configured or random per process |
| No secrets in the repository | The only credentials are the local PostgreSQL ones in `config/` and `compose.yaml`, valid for this stack only; the request-state key is optional configuration and absent from the committed files |
| No internals in errors, no payloads in logs | Tool failures are fixed sentences or name an argument; the service answers unexpected errors with a bare 500 problem and logs the cause. The service's request log carries method, path, status and duration; the server's own log lines carry event types, ids, addresses and errors; the legacy session log carries the size of a call's arguments at `debug`, not the arguments. No log line, at any level, carries a request or a result |
| Dependencies from official registries | Committed lockfiles (`bun.lock`, `Cargo.lock`), installed with `--frozen-lockfile` and `--locked` |

## Tests

`scripts/test.sh` runs the groups in order, and the whole run is the definition of done: `--static`, `--unit`, `--integration` and `--e2e` select a subset. Tests live outside the sources, in `test/unit` and `test/integration` of each Bun app and `tests/unit` and `tests/integration` of each crate, and wait on conditions with deadlines, never on fixed sleeps.

| Layer | What it runs against | What it proves |
| ----- | -------------------- | -------------- |
| Static | rustfmt, Clippy with warnings denied, Biome, ESLint, `tsc` | form and type correctness of both workspaces |
| Unit | pure logic and classes against mocked traits; no network, no database | each rule in isolation: argument mapping, the watcher's ordering, the state sealing, the hub's delivery, the map view's scenes (in happy-dom) |
| Property | fast-check in the unit tests of `@location-mcp/geodesy` | geodesy invariants over generated points: LLH round trips through ECEF and ENU, a geodesic undone by its inverse, azimuths in [0, 360), an area independent of the order of the vertices, a bounding box that contains every point within the radius |
| Integration, service | the service against PostgreSQL, in a dedicated test database (`location_test`) | routes, repositories, migrations, the event stream and its resumption |
| Integration, MCP | `location-client` against a native service instance on port 43263; `location-mcp-server` through an in-process rmcp client over a duplex, once per protocol era, with the service mocked; `location-mcp` through a real HTTP listener | the client against the real REST API; the MCP surface in both eras; the transport's checks, limits and shutdown |
| Snapshot | `insta` over the capabilities, the prompt listing, the resource template listing and the tool listings, in five files (`integration__server__server_capabilities.snap`, `integration__prompts__prompt_listing.snap`, `integration__resources__resource_template_listing.snap`, `integration__tools__tool_listing.snap` and `integration__tools__tool_listing_with_sampling.snap`) | the MCP surface changes only together with the behavior it records |
| End to end, stack | Bash against the Compose stack and `deploy/` (`scripts/lib/test-stack.sh`) | `up.sh` refusing a busy port, the version both apps report, ports on loopback, containers that do not run as root, read-only samples, a deploy package with both binaries, their configurations and `VERSION` and no sources or symbols, the database volume surviving a second `up.sh`, exit codes, and a purge that leaves nothing behind |
| End to end, MCP | the demo host's library (`Connection`, `Session` and the commands) against the stack's container over HTTP and the packaged server over stdio, each in both eras, with a scripted user; `cargo test -p location-demo --test e2e`, which the stack group runs once as a check | 13 scenario modules and 49 tests in `mcp/crates/location-demo/tests/e2e/`: each scenario runs on every target it concerns, so a failure names the transport and the era (`batches::stdio_2025_11_25`). They cover the tools, places, questions, resources, prompts and completion, batches and their cancellation, files, change notifications, the deprecated features, the map view's resource and the packaged `location-demo`; the Bash checks of the stack itself stay |

Unit tests mock only through the traits above. Integration tests use the real infrastructure and never assume a shared database is empty: what they create has a unique name.

## The demo host

Claude Code shows tools, prompts, resources and tasks, but documents no support for sampling, logging, completion, subscriptions or progress, and does not render MCP Apps. The demo host exercises those on both eras, so the features are checked by something other than the server's own tests.

It is an rmcp client, `location-demo`, in its own crate, `mcp/crates/location-demo`, which shares no code with the server's crates and depends on none of them. It plays host and user at once, with no model: the user picks tools, resources and prompts with commands, writes arguments as JSON and answers what the server asks. Its parts depend on three traits wired in the binary's `main`: `Connection`, the requests sent over rmcp's client peer; `User`, what the server asks of the user (a form, and on 2025-11-25 a sampling reply); and `Terminal`, reading a line and printing. Only `RmcpConnection`, the implementation of `Connection`, calls the requests of rmcp's client peer, so the rest is tested against mocks.

`--transport stdio|http` and `--protocol 2026-07-28|2025-11-25` are chosen per run; the 2026-07-28 default connects with `server/discover` and the other with the handshake. With a command after the options it runs that command and exits; without one it opens an interactive session. It declares form elicitation in both eras, the Tasks extension on 2026-07-28, sampling and roots on 2025-11-25, and no MCP Apps support. On 2026-07-28 it follows a batch task by polling `tasks/get`, and listens with one `subscriptions/listen` stream; on 2025-11-25 it subscribes per resource. How to use it is in [demo-host.md](demo-host.md); connecting the other hosts is in [client-setup.md](client-setup.md), and what to ask in [prompt-examples.md](prompt-examples.md).
