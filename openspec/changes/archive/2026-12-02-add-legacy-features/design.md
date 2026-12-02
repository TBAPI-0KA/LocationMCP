## Context

SEP-2577 deprecates roots, sampling and logging in MCP 2026-07-28. The specification keeps them functional there, over MRTR and `_meta` log levels, but says new implementations should not adopt them. The umbrella (`mcp-server`) decided that they exist only on the legacy path; this change builds them there and documents them as deprecated. Leaving them off the modern path is this project's choice and is compatible with the specification's wording.

rmcp marks the legacy APIs deprecated — `Peer::create_message`, `Peer::list_roots`, `enable_logging`, `notify_logging_message`, and the model types of the three features, `SetLevelRequestParams` and `LoggingLevel` among them — so the code that uses them sits in the `legacy` module, under one `#![allow(deprecated)]` at its top. `on_roots_list_changed` is not deprecated, and the handler's `set_level` names its parameter type through `legacy::logging::SetLevelParams`, an alias declared there, so no other module names a deprecated item. The handler tells the eras apart with `ctx.protocol_version()`, as the umbrella describes.

## Decisions

### Legacy only, with the migration documented

Each feature is offered only when `ctx.protocol_version()` is earlier than 2026-07-28 and the client declared the matching capability (`sampling`, `roots`); logging needs no client capability. `docs/development.md` names SEP-2577 and the migration the specification recommends for each feature, and shows what it does here:

| Feature | Recommended migration | Here |
|---|---|---|
| Roots | Tool parameters or server configuration | `[files] roots` is the configured form; client roots widen it on the legacy path |
| Sampling | Calling a model directly | `describe_place` asks the client's model on the legacy path |
| Logging | stderr | The server already logs to stderr; legacy sessions also receive notifications |

A 2026-07-28 request never causes a sampling or roots request or a log notification, and the `io.modelcontextprotocol/logLevel` value of its `_meta` is ignored.

### Capabilities

`get_info` is shared by both eras, so `logging` is declared there and appears in the `initialize` result; it sets the `logging` field of the built capabilities, which is not deprecated, rather than calling the builder's deprecated `enable_logging`. The handler's `discover` removes it, so `server/discover` does not advertise it. Sampling and roots are client capabilities and need nothing declared. A `logging/setLevel` request of 2026-07-28 is answered method-not-found, as rmcp answers a server without logging.

### Per-session state

What the features keep per session lives in `legacy::SessionState`: the session's `SessionLog` and its `SessionRoots`, both shared by `Arc` so that a call holds them while the session goes on. The state sits in the session's entry of `SubscriptionHub` (`add-mcp-resources`), next to its subscriptions: `open_session` takes it with the session's target, `session_state(id)` returns it, and the entry is dropped when the session closes, and only then: a send to it that fails or times out loses that notification or message alone. The handler builds the state from the session's peer when it registers the session. Nothing here is stored for 2026-07-28 requests.

`call_tool` reaches the state through the handler's session slot, for a legacy request only, and puts it in the call's `RequestContext` extensions, rmcp's per-request type map. The routes are built once and see only the context, so they find it there with `SessionState::of(context)`; a 2026-07-28 call has none, which is how every legacy feature stays off the modern path.

### Sampling: `describe_place`

- **Tool.** `describe_place` takes `id` and has the annotations of the umbrella table: not read-only, destructive, not idempotent, closed-world, a new `Effect::Rewrites` of the tool definitions. It returns the updated place, which its result links like `update_place`'s.
- **Listing.** The handler keeps two tool routers built once: every client's, and the same plus `describe_place` from `tools::places::sampling_router`. `list_tools` and `call_tool` take the second only for a legacy client that declared `sampling` (`legacy::sampling::offered`); for everyone else the tool does not exist, and calling it is rmcp's unknown-tool protocol error. The 2026-07-28 listing is the same for every client, so its cache hint stays valid.
- **Request.** `sampling/createMessage` with a system prompt asking for one factual sentence about the place, as it would read in a gazetteer; one user message holding the place as JSON; and a token limit, a constant of 200.
- **Result.** The text blocks of the answer, joined and trimmed, are stored as the place's description with `update_place` semantics, and the updated place is returned. A refusal by the client, a protocol error, or a response without text (an image, or an empty string) ends in an `isError` result, and nothing is stored. A text the service rejects, for instance for its length, is reported as the service's validation problem, and nothing is stored. Like a question, the request honors the call's cancellation, and a cancelled call stores nothing.
- **Seam.** A `Sampler` trait, implemented over `Peer` and mocked in unit tests, so the flow runs against a mocked `LocationService` too. The handler, `legacy::sampling::describe_place`, takes the service, the sampler, the call's cancellation and the arguments; its route, built by `tools::sampling_route` like the other place tools', makes the sampler from the call's peer.

### Roots

- **Which clients.** Legacy clients that declared `roots`. `convert_file` then accepts files inside the client's roots as well.
- **Asking.** The server calls `roots/list` on the first `convert_file` of the session, before the call reads its file, and keeps the answer in the session's `SessionRoots` until the client sends `notifications/roots/list_changed`, which `on_roots_list_changed` turns into a new generation, so the next call asks again. Nothing is locked while the client answers: calls that find no answer kept each ask, rather than queue behind a client that is slow to answer, and an answer never replaces one asked in a later generation; an answer to a request that a change overtook is kept under its old generation, so it is asked again too. A client that does not answer within `ROOTS_TIMEOUT`, 10 s, or answers with an error, has no roots for that call, and nothing is kept. The wait races the call's cancellation: a call cancelled meanwhile stops at once, reads no file and creates no job.
- **Resolution.** `legacy::roots::local_path` turns a `file://` URI into a local path through the `url` crate (percent-decoding and Windows drive letters included), a pure function; other schemes are left out. The paths are canonicalized where the file system is, by `FsFileAccess` at each read, and a path that does not exist is left out there.
- **Precedence.** Configured roots always apply. `FileAccess::read_points` takes the client's roots as a second argument, and `FsFileAccess` adds their canonical forms to the configured roots for that read; the check itself — absolute path, canonicalization with every link resolved, containment, regular file — is unchanged, so a symbolic link out of a client root fails like one out of a configured root, and the error names every allowed directory of the call.
- **Containers.** In the Docker container the client's host paths do not exist, so they are ignored there, and client roots matter only to the stdio binary. `docs/development.md` says so.
- **Prompts.** The path completion of `add-mcp-prompts` keeps to the configured roots; client roots are not offered.
- **Seam.** A `ClientRoots` trait over `Peer::list_roots`, answering the root URIs, mocked in unit tests. `legacy::roots::client_roots(context)` is the call's entry: the roots of a legacy call whose client declared `roots`, none otherwise, and `None` once the call is cancelled while its client is asked; the `convert_file` route asks it and passes the answer to `tools::batch::file_request`, or ends the cancelled call.

### Logging

- **Level.** `logging/setLevel` stores a per-session level; it is `info` until the client sets one. A message below the session's level is not sent.
- **Logger.** `location-mcp`, sent with `notify_logging_message` to legacy sessions only.
- **Messages.**
	- `info`: a job of this session is submitted, and ends (the point count and the duration); this session's call creates, updates or deletes a place.
	- `warning`: the service is unreachable during this session's call; and, to every legacy session, the event feed disconnects or connects.
	- `debug`: each tool call, with the size of its arguments.
- **Content.** No level carries arguments or results; debug carries their size only. The texts are constants of `legacy::logging` or name only counts, the tool and the duration. This holds the security baseline's rule that payloads appear in logs at debug level at most, and here not even there.
- **Tool calls.** `call_tool` sends the `debug` message before it routes a legacy call.
- **Outages and place changes.** A legacy call's routes use `ReportingService`, a `LocationService` over the shared one that tells the session's log when a request fails as `Unavailable` or `Timeout`, and when `create_place`, `update_place` or `delete_place` succeeds; `legacy::logging::service_for(service, context)` picks it for a call with a session state. The messages follow what the service did, not which tool ran: a declined deletion tells nothing, and `describe_place` tells an update.
- **Jobs.** Batches on the legacy path run inside the call. `JobWatcher::run` submits the job and follows it, so `SessionLog::job` wraps that run: it tells the submission as the call hands the request over ("Submitting a batch job of N points.", "point" for one), and once the run answers, how the job ended and after how many milliseconds, or the outage when the service could not take the job.
- **Feed.** The `EventRelay`, which already follows the feed, maps `Disconnected` and `Connected` to `SubscriptionHub::feed_changed`, where they used to map to nothing; the hub queues the warning in every legacy session's outbox, as it queues notifications, and sends it from there, bounded by its delivery timeout. A session's outbox holds one feed warning at most: one still waiting takes the newer state and keeps its turn, so a session that falls behind is told where the feed stands rather than every transition. A session that does not take a warning misses it and keeps its entry. Every `Connected` is told, the first one included, so its text says that the stream is connected rather than reconnected.
- **Seam.** `SessionLog`, a value in the session's state, holds the level and a `LogSink`, the trait over `Peer` that sends `notifications/message`; the handler, the routes and the hub call it at the points above. Unit tests drive it, `ReportingService` and the hub with a recording sink, `MockLogSink` with a `returning` closure.

### Last commit of the stage

This is the stage's last commit. Besides this change, it marks stage 3 done in `openspec/ROADMAP.md` and archives the umbrella `mcp-server`; the umbrella's tasks list that work, and this change's tasks list its own.

### Tests

- **Unit** (`tests/unit/legacy`): URI to path conversion (file, other scheme, percent-encoding, drive letters); the level filter and every message, and that none carries arguments or results; `ReportingService`; the sampling flow against mocked `Sampler` and `LocationService` for text, refusal, empty text, non-text content, a service rejection, an unknown place and a cancelled call; root caching, invalidation, a failed answer, the timeout, a call cancelled while it waits, and a call that does not wait for another call's request, against a mocked `ClientRoots`. The hub's and the relay's unit tests cover the feed warnings, a warning that takes the newer state while it waits included. A root that does not exist needs the file system, so the integration tests cover it.
- **Integration, legacy era** (`tests/integration/legacy`, in-process transport; the test client's `ClientHandler` answers sampling and roots and records log messages):
	- Sampling answered (the description is stored) and refused (`isError`, nothing stored).
	- `describe_place` absent for a legacy client without sampling.
	- Roots from a temporary directory widen `convert_file` and are asked once; `roots/list_changed` makes the server ask again; a non-file root and a missing directory are ignored; a link out of a client root is refused, through a directory junction on Windows; path completion keeps to the configured roots.
	- Logging: the default level, `setLevel` filters, the size of the arguments at `debug`, a place change told to its session only, messages for a job, an outage, and the feed's transitions to every legacy session.
- **Integration, 2026-07-28:** `describe_place` is absent; `server/discover` has no `logging`, `initialize` has it; no sampling or roots request reaches the client; a `logLevel` in `_meta` produces no notification; files in a client root stay refused.
- **Snapshot:** the tool listing for a legacy client with sampling, `tool_listing_with_sampling` next to the tool listing's snapshot.

## Dependencies

| Crate | Why |
|---|---|
| `url` | Parsing `file://` root URIs into local paths, with percent-decoding and Windows drive letters; already in the workspace for the binary's configuration |

## Risks

- [Claude Code documents roots but not sampling or logging] → sampling and logging are proven by the integration tests; an rmcp client or a host on 2025-11-25 that supports them shows them.
- [A client's root lists a huge tree, or a path that moves] → roots only allow reads; the file limits of `add-batch-conversions` still apply, and the list is asked again on `roots/list_changed`.
- [A client that declares `roots` never answers `roots/list`] → the request times out after 10 s, the client's roots count as empty for the call, and the configured roots apply.
- [The deprecated rmcp APIs change in a later release] → they are confined to the `legacy` module behind the three traits.
- [A legacy session that stops reading stalls its own calls' log messages] → as with progress notifications, the call waits for its own client; the feed's warnings go through the session's outbox in the hub, which holds one with the feed's latest state, so neither the relay nor another session waits for it, and a session that does not take one within the delivery timeout misses that warning only.
