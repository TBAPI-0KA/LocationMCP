## Context

Stage 5 adds a host and tests on the client side of the protocol, and the documentation of everything built so far. These facts shape it:

- **What Claude Code shows.** It supports tools, resources, prompts, form and URL elicitation, roots on 2025-11-25 and the Tasks extension, and shows a running task in its footer and in `/tasks`. Its documentation says nothing of sampling, logging, completion, resource subscriptions or the display of progress, and it does not render MCP Apps.
- **rmcp 3.12 as a client.**
	- The features `client`, `transport-child-process` (`TokioChildProcess` over a spawned server) and `transport-streamable-http-client-reqwest` (plain HTTP on reqwest 0.13, the workspace's line; TLS is a separate feature this stage does not need).
	- `ClientLifecycleMode::Discover` connects with `server/discover` for 2026-07-28 and `Initialize` with the handshake for 2025-11-25, over either transport. 2026-07-28 over HTTP is stateless, with `_meta` and the `Mcp-*` headers on every request; 2025-11-25 keeps a session with its GET stream. `peer_info()` holds the negotiated revision and the server's identity, capabilities and instructions.
	- `RunningService::call_tool` answers `input_required` rounds through the `ClientHandler` and retries the call, but refuses a task. `call_tool_once` returns any of the three answers: a result, an `input_required` result or a task. `get_task` and `cancel_task` exist; there is no polling helper.
	- `listen` opens a `subscriptions/listen` stream as a `Subscription` that alone receives its notifications; the set it follows cannot change in place. `subscribe` and `unsubscribe` remain for 2025-11-25, deprecated.
	- Every request carries a progress token. Progress, log messages and the notifications of 2025-11-25 reach the handler's hooks, which run in spawned tasks, in no guaranteed order.
	- Dropping a request's future cancels it: with `notifications/cancelled` over stdio and over 2025-11-25 HTTP, and by closing the response stream over 2026-07-28 HTTP, which the server takes as a cancellation.
- **The end-to-end group today** raises the stack and checks it from outside with Bash. Five of its checks send MCP requests with curl: discovery and the map view over stdio, the map view and two `convert_file` calls over HTTP.

Source: rmcp 3.12.0, https://docs.rs/rmcp/3.12.0, and its `service/client.rs`, `transport/child_process.rs` and `transport/streamable_http_client.rs`.

Decisions that belong to one change live in its design; this file holds the ones that cut across.

## Decisions

### Commit order

1. The host and its requests: after this commit it drives every tool to its result in both eras, the server's questions included.
2. What goes on after a request: tasks, cancellation and subscriptions.
3. The end-to-end tests, on the finished client.
4. The documentation, which describes all of it.

### A host without a model

The demo host plays both the host and the user; there is no model. The user picks tools, resources and prompts with commands, writes tool arguments as JSON, and answers what the server asks. A prompt is fetched and shown, not run: its messages are what a model would receive. On 2025-11-25 the user also writes the reply to a sampling request, which is the human review that sampling allows a host. The host declares no MCP Apps support, since a terminal cannot render the map, and the server answers the same without it.

### The crate

`mcp/crates/location-demo` holds a library and the binary `location-demo`. Like the server's crates, its parts depend on traits wired at one composition root, and its `mocks` feature derives the mockall mocks of those traits for its test targets. The traits that matter across changes:

- `Connection`: the requests the host sends, over rmcp's client peer. Its implementation is the only part that touches rmcp's request API, so the rest of the host is tested against its mock.
- `User`: what the server asks of the user — a form, and on 2025-11-25 a sampling reply. Its implementation asks in the terminal; the end-to-end tests implement it with scripted answers.
- `Terminal`: reading a line and printing, including printing while the user types.

The crate shares no code with the server's crates and depends on none of them: it is a client of the protocol, not of the server's types.

### Command line and configuration

`location-demo --config <file> --transport stdio|http [--protocol 2026-07-28|2025-11-25] [<command> [<argument> ...]]`. The transport and the revision are chosen per run; `--protocol` defaults to 2026-07-28, the primary revision. With a command after the options, the host connects, runs that one command, prints its output and exits, with a non-zero status when the command failed. Without one, it opens an interactive session that reads one command per line, from the keyboard or from a pipe. Both modes run the same commands with the same output. What does not change between runs comes from the TOML file, as for every app of the project: the server's URL, the server binary with its configuration for stdio, and the roots declared on 2025-11-25. Relative paths resolve against the file's own directory, as the server's `[files] roots` do, so the one file `config/location-demo.local.toml` works from `config/` and from `deploy/`. The host starts the stdio server in its own working directory, as Claude Code does, so `samples/capitals.csv` names the samples when the host runs from the repository root.

### Both eras

| | 2026-07-28 | 2025-11-25 |
|---|---|---|
| Connection | `server/discover`; stateless over HTTP | `initialize`; a session |
| Capabilities declared | form elicitation, and the Tasks extension from `add-demo-host-tasks-and-subscriptions` | form elicitation, sampling, roots |
| A question | an `input_required` result: the host asks the user, then retries the call with the state and the answers | `elicitation/create` during the call |
| A batch | a task, followed with `tasks/get`; before the Tasks extension, the call with progress | the call, with progress |
| Changes | one `subscriptions/listen` stream | `resources/subscribe`; list changes always |
| Sampling, roots, logging | neither declared nor shown | sampling replies typed by the user, roots from the configuration, log messages and the `level` command |
| Cancelling a call | `tasks/cancel` for a task; otherwise `notifications/cancelled` on stdio, a closed response stream on HTTP | `notifications/cancelled` |

### Packaging

`scripts/build.sh` builds both binaries in one release build and copies `location-demo` and `location-demo.local.toml` into `deploy/`, next to the server. The deploy package's leak check covers them unchanged. From the repository root, `deploy/location-demo --config deploy/location-demo.local.toml --transport stdio` starts the packaged server and talks to it.

### The end-to-end tests

- A test target `e2e` of `location-demo`, which plain `cargo test` leaves out. The end-to-end group runs it after `scripts/up.sh` and `scripts/build.sh`, against the stack it raised.
- Four targets: the stack's container over Streamable HTTP, and the packaged server over stdio, each with 2026-07-28 and 2025-11-25. Each scenario runs once per target, and a failure names the transport and the revision.
- They talk MCP only, through the demo host's `Connection` and with a scripted `User`. What the curl checks asserted moves into them; the Bash checks of the stack itself — ports, users, mounts, volumes, exit codes, the deploy package — stay as they are.
- The stack's database may hold a developer's data: the tests never assume it empty, give what they create unique names, and delete it at the end.

### The documentation

One home per fact, and links from everywhere else:

| Document | Holds |
|---|---|
| `README.md` | What the prototype is and shows, the quick start, the map of the documents |
| `docs/architecture.md` | Components, crates and seams, the path of a request, the eras, events, deployment, security, test layers |
| `docs/mcp-features.md` | The MCP surface by feature, per era and per missing capability; the reference sections of `docs/development.md` move here |
| `docs/client-setup.md` | Connecting a host: the stdio command and the HTTP endpoint, Claude Code, the demo host, MCPJam Inspector for the map, and VS Code, Cursor, Claude Desktop and MCP Inspector as their documentation describes |
| `docs/prompt-examples.md` | What to ask, by feature, and what the server does in response |
| `docs/demo-host.md` | Running and using the demo host, from `add-demo-host` on |
| `docs/development.md` | Building, running, configuring and testing the project |

### Specs in this stage

`add-demo-host` adds the capability `demo-host` and modifies the deploy package requirement of `dev-environment`. `add-demo-host-tasks-and-subscriptions` adds its requirements to `demo-host` and modifies the one on declared capabilities. `add-mcp-e2e-tests` adds the end-to-end tests to `dev-environment`. `add-documentation` changes no behavior and carries no spec delta (`skip_specs: true`), as `add-api-contracts` did in stage 2.

## Risks

- [rmcp changes how `call_tool_once` answers in a patch release] → the lockfile pins 3.12.0, and the end-to-end tests fail on an update that breaks the host.
- [A notification printed while the user types garbles the line] → `rustyline` prints above the prompt and redraws it; where a console cannot, the notification still prints on its own line.
- [Tests running in parallel see each other's changes on the shared stack] → the tests filter notifications by the URIs they created and wait on conditions with deadlines, never on sleeps.
- [On Windows, `scripts/build.sh` cannot replace `deploy/location-mcp.exe` or `deploy/location-demo.exe` while a host runs it] → the build fails before it changes anything, and the troubleshooting section says how to free the file.
- [The documents drift from the behavior] → each example in them is run once as written before its commit, and moved text is moved, not copied.
