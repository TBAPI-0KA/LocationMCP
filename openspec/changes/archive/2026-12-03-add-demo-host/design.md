## Context

The umbrella (`demo-host-and-docs`) fixes the crate, its three traits, the command line, the configuration, the packaging and what the host does in each era. This change builds the host up to every request and every request of the server. Tasks, cancellation and subscriptions follow in `add-demo-host-tasks-and-subscriptions`; until then a batch on 2026-07-28 is a call with progress, as for any client without the Tasks extension.

## Decisions

### Modules

`mcp/crates/location-demo/src`:

- `cli.rs`: clap's parser. `--config` is required as it is for the server, `--transport` takes `stdio` or `http`, `--protocol` takes `2026-07-28`, the default, or `2025-11-25`. The words after the options, if any, are the command to run once.
- `config.rs`: the TOML file, with unknown keys refused and paths resolved against the file's directory. A `binary` without an extension takes the platform's executable suffix, so `../deploy/location-mcp` names `location-mcp.exe` on Windows, as `.mcp.json` names the binary without one. Root directories are canonicalized at startup.
- `client.rs`: `DemoClient`, the rmcp `ClientHandler`. `get_info` declares the capabilities of the era. `create_elicitation` and `create_message` go to `User`, and `list_roots` answers the configured roots. `on_progress` and `on_logging_message` print through `Terminal`.
- `connection.rs`: the `Connection` trait — the requests below — and `RmcpConnection`, which connects per transport and era with `DemoClient` as its handler.
- `session.rs`: `Session`, which runs one command. It sends the command's requests through `Connection`, answers `input_required` rounds through `User`, and prints through `Terminal`.
- `commands.rs`: `Command`, and the parsing of a line into one, as pure functions.
- `render.rs`: pure functions that turn results, contents, prompts, completions, listings and the server's identity into text.
- `questions.rs`: `TerminalUser`, the `User` that asks through `Terminal`, with pure functions that read a field's input against its schema.
- `terminal.rs`: the `Terminal` trait and `LineEditor`, its implementation over rustyline.
- `repl.rs`: the interactive session. It reads a line, parses it and has `Session` run it, until `quit` or the end of input.
- `main.rs`: the composition root. It runs the one command or the interactive session.

The client announces itself as `location-demo` with the crate's version.

### Connecting

- stdio: `TokioChildProcess` over `<binary> --config <config> serve --transport stdio`, started in the host's working directory. Its stderr is piped and drained by a task that keeps the last 20 lines. They are printed when connecting fails or when the server exits during the session, and are otherwise not shown: the server's logs would bury the session.
- HTTP: `StreamableHttpClientTransport` with the configured URL and rmcp's defaults.
- 2026-07-28: `ClientLifecycleMode::Discover` with 2026-07-28 as the only preferred revision. 2025-11-25: `ClientLifecycleMode::Initialize` with a client configuration of that revision.
- The banner comes from `peer_info()`: `location-mcp a1b2c3d`, the revision, the transport, the capabilities, and the extensions with their identifiers. The interactive session opens with it, and `info` prints it with the server's instructions.
- A failed connection ends the program with status 1 and the reason, followed over stdio by the server's last lines.

### Commands

| Command | Request |
|---|---|
| `help` | none: the commands with one line each |
| `info` | none: the banner and the instructions |
| `tools` | `tools/list`, every page |
| `call <tool> [<arguments>]` | `tools/call`; the arguments are a JSON object, `{}` when omitted |
| `resources` | `resources/list`, every page |
| `templates` | `resources/templates/list` |
| `read <uri>` | `resources/read` |
| `prompts` | `prompts/list` |
| `prompt <name> [<argument>=<value> ...]` | `prompts/get` |
| `complete <prompt or template> <argument> [<prefix>]` | `completion/complete`; a reference that contains `://` is a resource template, any other a prompt; the prefix is empty when omitted |
| `level <level>` | `logging/setLevel`, 2025-11-25 only |
| `quit` | none: ends the interactive session, as the end of input does |

Words are separated by whitespace; the JSON of `call` runs to the end of the line. An unknown command, a malformed line or arguments that are not a JSON object print what is wrong and send nothing. A protocol error prints its code and message.

### Two modes

- **One command.** The words after the options are the command, as the shell split them. The JSON of `call` is one quoted argument, and words that follow it are joined to it with spaces. They are parsed as the session parses a line. The host prints no banner, only the command's output. It then closes the connection and exits: with status 0, or with 1 after a usage error, a protocol error or an `isError` tool result. `quit` is refused, having no session to end. A question during the command is asked on the terminal, as in the session.
- **Interactive session.** Without a command, the host prints the banner and reads commands until `quit` or the end of input. An error leaves the session open. Ending it closes the connection, which stops a stdio server.

The same `Session` runs both. It reports whether a command failed, which only the one-command mode turns into an exit status.

### What is shown

- Tool results: each content block in order — text as it is, a resource link as its URI and name, an embedded resource as its URI and text. An `isError` result begins with `Error:`. The structured content is not printed again, since the server's first text block is its copy.
- Resource contents: text, pretty-printed when it is JSON. A blob, or the map view's HTML, appears as its MIME type and size, not its content.
- Prompts: each message with its role; an embedded resource with its URI and text.
- Listings: one line per item. A tool shows its name, title and annotations (read-only, destructive, idempotent, open-world); a resource its URI and name; a template its URI template; a prompt its name and arguments.
- Completions: the values, then the total and whether more exist when the server gives them.
- Progress: `progress 120/1000: Converted 120 of 1000 points`, on a line of its own as each notification arrives.
- Log messages: `log info location-mcp: <data>`, the data as compact JSON.

### Questions

A form shows its message and asks for accept, decline or cancel; accept is the default. On accept the host asks the required fields first, in the order of the schema's `required` list, then the others in the order they came over the wire. A JSON object's members carry no intended order, and the server, which serializes its forms through a sorted map, sends them alphabetically, which would ask for the optional `height` before `latitude`. The question shows the field's title or name, its description, type, bounds, allowed values and default, and whether it is required. An empty line takes the default, leaves an optional field out, or asks a required field again. A value that does not parse as the field's type, or lies outside its bounds or allowed values, is asked again with the reason. Booleans take `y`, `yes`, `true`, `n`, `no` and `false`. The end of input or Ctrl+C during a question cancels it. A URL-mode request, which the host does not declare, is declined.

On 2026-07-28 `Session` sends `tools/call` through `call_tool_once` and matches its three answers. For an `input_required` result, `User` answers each elicitation request, in the order of the request keys. The call is then sent again with the result's `requestState` and the answers in `inputResponses`, for at most 10 rounds, the limit of rmcp's own helper. rmcp's `RunningService::call_tool` would answer the rounds itself, but it refuses a task, which the next change needs. On 2025-11-25 the server's `elicitation/create` reaches `DemoClient::create_elicitation` during the call, and the same `User` answers.

### Deprecated features, on 2025-11-25

- Sampling: the system prompt, each message with its role, and the token limit are shown, and the user types the reply. A non-empty reply goes back as the assistant's text, with the model name `location-demo` and stop reason `endTurn`. An empty reply declines with error code -1, which the specification uses for a rejected request.
- Roots: the `[roots] directories`, each a `file://` root named after its directory. The list is fixed for the session, so `listChanged` is not declared. A directory that does not exist stops the host at startup, naming it.
- Logging: messages are shown as they arrive, and `level` sends `logging/setLevel`. On 2026-07-28, `level` prints that logging is offered on 2025-11-25 only, and sends nothing.

### The terminal

`LineEditor` runs rustyline's editor on a thread of its own and serves `read_line` and `print` from the async side over channels. The loop, the questions and the handler's hooks therefore share one editor. A print that arrives while a line is being read goes through rustyline's external printer, which prints above the prompt and redraws it. When the input is not a terminal, as with a pipe or a file, rustyline reads plain lines, so a script of commands runs unchanged.

### Packaging

`scripts/build.sh` runs `cargo build --release --locked --bin location-mcp --bin location-demo` and copies the second binary and `config/location-demo.local.toml` into `deploy/`. `stack_deploy_package_is_clean` in the end-to-end group checks for both.

### Dependencies

- rmcp, already in the workspace: the demo host's crate enables `client`, `transport-child-process` and `transport-streamable-http-client-reqwest`. The child-process feature brings `process-wrap`. The HTTP feature brings `sse-stream` and reqwest 0.13 with `json` and `stream`, the reqwest line the workspace already uses, without TLS: the endpoint is plain HTTP on 127.0.0.1.
- `rustyline` (MIT): line editing, history, and printing above the prompt from another thread.
- tokio's `process` feature, for the child process.

The rest comes from the workspace: clap, serde, toml, serde_json, anyhow, thiserror, url and async-trait, with mockall and tempfile for the tests.

### Tests

Unit tests (`tests/unit`, one module per source module):

- Command parsing: every command, missing words, JSON to the end of the line, `argument=value` pairs.
- Rendering of each content kind, listing, completion and banner.
- Field input against schemas: each type, bounds, allowed values, defaults, required fields.
- Configuration parsed from text: unknown and missing keys, relative paths, the executable suffix, the URL's scheme.
- `DemoClient`'s capabilities in each era.
- `Session` against mocked `Connection`, `User` and `Terminal`:
	- an `input_required` result answered and sent again with the state and the answers;
	- a declined form;
	- the round limit;
	- a protocol error printed;
	- `level` on 2026-07-28;
	- a failed command reported as failed: a usage error, a protocol error, an `isError` result.
- `TerminalUser` against a mocked `Terminal`.

Integration tests (`tests/integration`): configuration files on disk — the shipped file, roots canonicalized, a missing root, an unreadable file — since unit tests touch no files.

The connection itself meets the real server in the end-to-end tests of `add-mcp-e2e-tests`. By hand: a session per transport and era against the stack.
