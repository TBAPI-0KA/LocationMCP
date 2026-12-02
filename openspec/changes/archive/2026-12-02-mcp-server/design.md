## Context

Stage 3 puts the MCP surface on the runtime of stage 1 and the service of stage 2. Three facts shape it:

- **rmcp 3.12 serves both eras, with gaps.** It serves 2026-07-28 statelessly — `server/discover`, per-request `_meta`, multi-round-trip requests (MRTR), `subscriptions/listen`, the Tasks extension — and earlier revisions on the initialize handshake with sessions. Its gaps:
	- no elicitation call works in both eras: server requests are refused on 2026-07-28, input-required results on earlier revisions;
	- of the two Tasks designs it implements only the 2026-07-28 extension;
	- `subscriptions/listen` comes with hooks and a sink per listener, but no fan-out;
	- stateless HTTP builds a handler per request.
- **2026-07-28 deprecates roots, sampling and logging (SEP-2577).** They remain specified, over MRTR too, but new implementations should not adopt them.
- **Claude Code is the acceptance host.** It negotiates 2026-07-28 by default, and 2025-11-25 when started with `MCP_PROTOCOL_NEGOTIATION=legacy`. It supports tools, resources, prompts, form and URL elicitation, roots, list-change notifications and the Tasks extension. Its documentation says nothing about sampling, logging, completion, resource subscriptions or how progress is displayed.

Decisions that belong to one change live in its design; this file holds the ones that cut across.

## Decisions

### Commit order

1. The client, because every MCP feature calls the service.
2. Tools, together with the Claude Code configuration, so each later commit can be tried from Claude Code.
3. Resources and subscriptions, which bring in the event stream.
4. Batch conversions, which build on the tools and the stream.
5. Prompts, which complete over places and files.
6. Elicitation, which adds questions to tools that exist by then.
7. The deprecated features, last.

### Crates and seams

- `mcp/crates/location-client` (new): DTOs mirroring `@location-mcp/contracts`, the `LocationService` trait with its HTTP implementation, and `EventFeed`, the one follower of `/api/v1/events` per process.
- `mcp/crates/location-mcp-server`: the MCP surface. It depends on the client's traits and on its own (file access, for one), never on reqwest.
- `mcp/crates/location-mcp`: the composition root — configuration, the client, the event feed, the handler, the transports.

Traits with async methods use `async-trait`, so they can be shared as `Arc<dyn …>`. A crate that defines traits has a `mocks` feature that derives mockall mocks from them. Its test targets enable the feature, so each trait has exactly one mock.

### One handler, two eras

`LocationMcpServer` implements `ServerHandler` by hand. Tools and prompts are registered through rmcp's builder API — `ToolRouter` with `ToolRoute`, `PromptRouter` with `PromptRoute` — rather than its attribute macros, following the project's preference for fluent configuration. A request is modern when `ctx.protocol_version()` is 2026-07-28 or later, and legacy otherwise.

| Feature | 2026-07-28 | Earlier revisions | Client lacks the capability |
|---|---|---|---|
| Elicitation | `input_required` with sealed `requestState` (MRTR) | `elicitation/create` during the call | A documented fallback per flow |
| Batch conversions | A Task, when the client declares `io.modelcontextprotocol/tasks` | The call, with progress notifications | The call, with progress notifications |
| Change notifications | `subscriptions/listen` | `resources/subscribe` | — |
| Sampling, roots, logging | Not offered | Offered, deprecated | Not used |

The server still accepts every revision rmcp knows, as stage 1 decided. The tests cover 2025-11-25 and 2026-07-28.

### Statelessness

Nothing a 2026-07-28 request needs survives in server memory between requests. A task is the service's job, and MRTR state travels sealed in `requestState`.

The handler is cloned per request, and the clones share their dependencies behind `Arc`s: the client, the event feed, the subscription hubs and the state codec. Legacy sessions keep what 2025-11-25 needs per session: subscriptions, roots and the log level.

### The MCP surface

None of the tools touches anything beyond the service and the allowlisted files, so every tool is closed-world (`openWorldHint` false):

| Tool | Change | Read-only | Destructive | Idempotent |
|---|---|---|---|---|
| `convert_coordinates` | `add-mcp-tools` | yes | no | yes |
| `measure_distance` | `add-mcp-tools` | yes | no | yes |
| `find_destination` | `add-mcp-tools` | yes | no | yes |
| `measure_area` | `add-mcp-tools` | yes | no | yes |
| `list_places` | `add-mcp-tools` | yes | no | yes |
| `find_nearby_places` | `add-mcp-tools` | yes | no | yes |
| `create_place` | `add-mcp-tools` | no | no | no |
| `update_place` | `add-mcp-tools` | no | yes | yes |
| `delete_place` | `add-mcp-tools` | no | yes | yes |
| `convert_points` | `add-batch-conversions` | no | no | no |
| `convert_file` | `add-batch-conversions` | no | no | no |
| `describe_place` | `add-legacy-features` | no | yes | no |

`convert_points` and `convert_file` are not read-only, because each call creates a job in the service.

Resources are all `application/json`:

- `location://places/{id}`: listed by `resources/list`, and a template.
- `location://jobs/{id}` and `location://jobs/{id}/result`: templates.

Prompts: `convert-file`, `explore-place` and `compare-places`.

By the end of the stage the server declares `tools`, `resources` (with `subscribe` and `listChanged`), `prompts`, `completions` and the Tasks extension, and `logging` to legacy clients only. The tool and prompt lists are fixed per build, so neither declares `listChanged`.

### Errors

Tool failures are results with `isError`, and their text never carries URLs, status lines or internals:

- The service's validation problems become one line per invalid argument.
- Its 404 and 409 problems become a sentence naming the place or job.
- An unreachable service becomes a fixed message.

Arguments that do not match a tool's input schema are `isError` results too, naming the member, so a model can correct its call. Protocol errors stay protocol errors: an unknown tool, an unknown resource (`-32602`, which rmcp reports to legacy clients as `-32002`), an invalid prompt argument. When the service is unreachable during a resource read, a listing or a prompt, the error is `-32603` with a fixed message.

### Caching hints

The 2026-07-28 results of `server/discover`, `tools/list`, `prompts/list` and `resources/templates/list` change only with the build, so they carry `ttlMs` 300000. `resources/list` and `resources/read` describe live data and carry `ttlMs` 0. Every scope is `public`, since nothing differs between clients.

### Configuration

Each change adds the keys it uses to every MCP configuration file, local and docker:

- `[service]`, from `add-mcp-tools`.
- `[files]` and `[tasks]`, from `add-batch-conversions`.
- `[request_state]`, from `add-elicitation`. It is the only optional section: without it, the key is generated per process, as the security baseline says.

Relative paths in a configuration file resolve against the file's own directory, so `config/` and `deploy/` both reach the samples as `../samples`. The event feed's timings and the other tunables are constants.

### Claude Code as the acceptance host

`.mcp.json` declares two servers:

- `location`: Streamable HTTP at `http://127.0.0.1:43261/mcp`, available after `scripts/up.sh`.
- `location-stdio`: the packaged binary in `deploy/`, available after `scripts/build.sh`. It also needs the stack's service.

Claude Code uses 2026-07-28 by default, and 2025-11-25 when started with `MCP_PROTOCOL_NEGOTIATION=legacy`; that variable belongs to Claude Code, not to the server.

Sampling, logging, completion, resource subscriptions and progress have no documented support in Claude Code. They are proven by the integration tests, which drive both eras through an rmcp client, and from stage 5 on by the demo host.

### Tests

- **Unit:** handlers, mappings and parsers against mocked traits, with no network and no files.
- **Integration:**
	- The MCP surface through an rmcp client over an in-process duplex transport: once with `Discover` for 2026-07-28 and once with `Initialize` for 2025-11-25. Mocks or fakes from the test tree stand in for the service.
	- HTTP-level checks where the transport matters: progress on stateless response streams, and listen streams.
	- The client crate against a real service on 127.0.0.1:43263, which `scripts/test.sh` starts from the Bun workspace with the `location_test` database.
- **Snapshots:** the tool, prompt and resource-template listings, with insta.

### Specs in this stage

Each change adds its own capability, and `mcp-runtime` and `dev-environment` grow where the binary and the scripts do. Where a change alters behavior an earlier change of this stage specified, its delta modifies that requirement instead of contradicting it from elsewhere:

- `add-elicitation` modifies the ENU-origin requirements of `mcp-tools` and `mcp-batch-conversions` and the deletion requirement of `mcp-tools`.
- `add-legacy-features` modifies the file-access requirement of `mcp-batch-conversions`.

## Risks

- [Claude Code never displays progress or task status text] → the task status message carries the progress, and `/tasks` lists the task; the integration tests assert the notifications themselves.
- [A batch on the legacy path outlasts Claude Code's 60-second HTTP request limit] → `.mcp.json` raises the HTTP server's `timeout`; on 2026-07-28, Tasks avoid the limit.
