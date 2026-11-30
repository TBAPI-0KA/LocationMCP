## Context

SEP-2577 deprecates roots, sampling and logging in MCP 2026-07-28. The specification keeps them functional there, over MRTR and `_meta` log levels, but says new implementations should not adopt them. The umbrella (`mcp-server`) decided that they exist only on the legacy path; this change builds them there and documents them as deprecated. Leaving them off the modern path is this project's choice and is compatible with the specification's wording.

rmcp marks the legacy APIs deprecated — `Peer::create_message`, `Peer::list_roots`, `on_roots_list_changed`, the `set_level` handler, `enable_logging` and `notify_logging_message` — so the code that uses them carries a scoped `#[allow(deprecated)]` in the `legacy` module only. The handler tells the eras apart with `ctx.protocol_version()`, as the umbrella describes.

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

`get_info` is shared by both eras, so `logging` is declared there and appears in the `initialize` result. The handler overrides `discover` to remove it, so `server/discover` does not advertise it. Sampling and roots are client capabilities and need nothing declared.

### Per-session state

What the features keep per session — the log level and the roots — lives in the session's entry of `SubscriptionHub` (`add-mcp-resources`), next to its subscriptions. The entry is created when a legacy session initializes and dropped when it closes. Nothing here is stored for 2026-07-28 requests.

### Sampling: `describe_place`

- **Tool.** `describe_place` takes `id` and has the annotations of the umbrella table: not read-only, destructive, not idempotent, closed-world. It returns the updated place.
- **Listing.** `list_tools` adds it only for a legacy client that declared `sampling`; for everyone else it does not exist, and calling it is an unknown-tool protocol error. The 2026-07-28 listing is the same for every client, so its cache hint stays valid.
- **Request.** `sampling/createMessage` with a system prompt asking for one factual sentence about the place, as it would read in a gazetteer; one user message holding the place as JSON; and a token limit, a constant of 200.
- **Result.** The returned text, trimmed, is stored as the place's description with `update_place` semantics, and the updated place is returned. A refusal by the client, a protocol error, or a response without text (an image, or an empty string) ends in an `isError` result, and nothing is stored. A text the service rejects, for instance for its length, is reported as the service's validation problem, and nothing is stored.
- **Seam.** A `Sampler` trait, implemented over `Peer` and mocked in unit tests, so the flow runs against a mocked `LocationService` too.

### Roots

- **Which clients.** Legacy clients that declared `roots`. `convert_file` then accepts files inside the client's roots as well.
- **Asking.** The server calls `roots/list` once per session, on the first `convert_file` that needs it, and keeps the answer until the client sends `notifications/roots/list_changed`, which drops it so the next call asks again.
- **Resolution.** `file://` URIs become local paths through the `url` crate (percent-decoding and Windows drive letters included) and are canonicalized. Other schemes, and paths that do not exist, are ignored.
- **Precedence.** Configured roots always apply. The client's canonical roots are passed to `FileAccess` as additional allowed directories for the call; the check itself — absolute path, canonicalization with every link resolved, containment, regular file — is unchanged, so a symbolic link out of a client root fails like one out of a configured root.
- **Containers.** In the Docker container the client's host paths do not exist, so they are ignored there, and client roots matter only to the stdio binary. `docs/development.md` says so.
- **Prompts.** The path completion of `add-mcp-prompts` keeps to the configured roots; client roots are not offered.
- **Seam.** A `ClientRoots` trait over `Peer::list_roots`, mocked in unit tests.

### Logging

- **Level.** `logging/setLevel` stores a per-session level; it is `info` until the client sets one. A message below the session's level is not sent.
- **Logger.** `location-mcp`, sent with `notify_logging_message` to legacy sessions only.
- **Messages.**
	- `info`: a job of this session is submitted, and ends (the point count and the duration); this session's call creates, updates or deletes a place.
	- `warning`: the service is unreachable during this session's call; and, to every legacy session, the event feed disconnects or reconnects.
	- `debug`: each tool call, with the size of its arguments.
- **Content.** No level carries arguments or results; debug carries their size only. This holds the security baseline's rule that payloads appear in logs at debug level at most, and here not even there.
- **Jobs.** Batches on the legacy path run inside the call, so the call itself knows when its job is submitted and when it ends.
- **Feed.** A task in the registry follows the connection state of the event feed and notifies every legacy session on each transition.
- **Seam.** A `SessionLog` value in the registry holds the level and the peer; the handler calls it at the points above. Unit tests drive it with a recording sink.

### Last commit of the stage

This is the stage's last commit. Besides this change, it marks stage 3 done in `openspec/ROADMAP.md` and archives the umbrella `mcp-server`; the umbrella's tasks list that work, and this change's tasks list its own.

### Tests

- **Unit** (`tests/unit/legacy`): URI to path conversion (file, other scheme, missing path, percent-encoding); the level filter; the sampling flow against mocked `Sampler` and `LocationService` for text, refusal, empty text and a service rejection; root caching and invalidation against a mocked `ClientRoots`.
- **Integration, legacy era** (in-process transport; the test client's `ClientHandler` answers sampling and roots):
	- Sampling answered (the description is stored) and refused (`isError`, nothing stored).
	- `describe_place` absent for a legacy client without sampling.
	- Roots from a temporary directory widen `convert_file`; `roots/list_changed` makes the server ask again; a non-file root is ignored.
	- Logging: `setLevel` filters, and messages arrive for a job.
- **Integration, 2026-07-28:** `describe_place` is absent; `server/discover` has no `logging`; no sampling or roots request reaches the client; a `logLevel` in `_meta` produces no notification.
- **Snapshot:** the tool listing for a legacy client with sampling.

## Dependencies

| Crate | Why |
|---|---|
| `url` | Parsing `file://` root URIs into local paths, with percent-decoding and Windows drive letters |

## Risks

- [Claude Code documents roots but not sampling or logging] → sampling and logging are proven by the integration tests; an rmcp client or a host on 2025-11-25 that supports them shows them.
- [A client's root lists a huge tree, or a path that moves] → roots only allow reads; the file limits of `add-batch-conversions` still apply, and the list is asked again on `roots/list_changed`.
- [A client that declares `roots` never answers `roots/list`] → the request fails or times out, the client's roots count as empty for the call, and the configured roots apply.
- [The deprecated rmcp APIs change in a later release] → they are confined to the `legacy` module behind the three traits.
