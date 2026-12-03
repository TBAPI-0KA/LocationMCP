## Context

`docs/development.md` grew with each stage to about 500 lines. Its sections on resources, batch conversions, prompts, questions, deprecated features and the map view are the reference of the MCP surface; "Using the server from Claude Code" is client setup. `docs/demo-host.md` exists from `add-demo-host` on. The umbrella (`demo-host-and-docs`) fixes which document holds what.

## Decisions

### Readers

- The README is for someone deciding whether to look further. It says what the prototype is and shows, and gets them from a clone to a first prompt in a few commands.
- `architecture.md` and `mcp-features.md` are for someone reviewing the design: why it is built this way, and what exactly it offers over MCP.
- `client-setup.md` and `prompt-examples.md` are for someone trying it: how to connect a host, then what to ask it.
- `development.md` is for someone changing it.

### Moved, not copied

Each fact has one home, and the other documents link to it. The reference sections of `docs/development.md` move to `docs/mcp-features.md` with their content, updated where stage 5 changed it. Its Claude Code section moves to `docs/client-setup.md`, and so do the MCPJam steps from its map view section. What stays in `docs/development.md` keeps its wording.

### `mcp-features.md`

It opens with a table of every feature: what a 2026-07-28 client gets, what a 2025-11-25 client gets, and the fallback for a client that lacks the capability. A section per feature follows. The tool catalog comes from the stage 3 design: names, annotations and what each tool does. Each section ends with where to see the feature: in Claude Code where it shows it, otherwise in the demo host.

### `architecture.md`

- One component diagram, in Mermaid, which GitHub renders and which stays text in the repository. The diagram shows the host, the server's transports, the service, PostgreSQL and the event stream.
- Prose and tables for the rest: the crates with their traits and the composition root; a tool call from the host to the database and back; a batch job from submission to the last progress notification; what each era keeps between requests; the map view from Bun's build to `include_str!`; Compose and the native package; how each point of the security baseline is met; and the test layers, each with what it proves.

### Prompt examples

- Grouped by feature. Each example gives the prompt, the era where that matters, the tool calls or requests it leads to, and what the user sees.
- MCP prompts appear in the two forms Claude Code accepts, `/location:convert-file (MCP) samples/capitals.csv ecef` and `/mcp__location__convert-file samples/capitals.csv ecef`. The text says that without `(MCP)` the command is unknown.
- Features Claude Code does not show — sampling, logging, completion, subscriptions — are shown as demo host commands, with what the host prints.
- Every example is run once as written before the commit, in the era it names, and its outcome described as observed.

### Hosts not run here

`client-setup.md` also configures VS Code, Cursor, Claude Desktop and MCP Inspector, for both transports where the host offers them. Each configuration follows the host's own documentation, which the section links. The document says which hosts the project is verified with — Claude Code, the demo host and MCPJam Inspector — and that the others follow their documentation.

### Facts to get right

- On Windows, `scripts/build.sh` cannot replace a binary in `deploy/` while a host runs it, Claude Code's `location-stdio` server included. The way out: end the sessions that use it, or move the running file aside within the same volume, then build again.
- Claude Code does not render MCP Apps. The map is shown in MCPJam Inspector, which connects with 2025-11-25 and ends a call after 10 seconds.
- Claude Code resolves `.mcp.json`'s stdio paths against the directory it starts in, so it starts at the repository root.

### Content

The project's content rules apply: technical, concise copy without marketing claims; no personal data; sample data that is public fact. The documents describe the prototype as built.

### Verification

- Every relative link and anchor resolves, checked with a throwaway script.
- Every command in the documents is run once as written. The exception is the configuration of the hosts not run here, which is checked against their documentation.
- `scripts/test.sh` passes.
