## Why

The first half of the demo host: a terminal host that connects to the server in either protocol era and over either transport, sends every kind of request, and answers what the server asks. After this commit every tool can be driven to its result from the terminal. The features Claude Code does not show become visible: completion, progress, and on 2025-11-25 sampling and log messages.

## What Changes

- `mcp/crates/location-demo`: a library and the binary `location-demo`, started with `--config`, `--transport stdio|http` and `--protocol 2026-07-28|2025-11-25`.
- `config/location-demo.local.toml`: the stack's HTTP endpoint, the packaged server and its configuration, and the repository root as the one root.
- The connection: over stdio the host starts the packaged server, over HTTP it uses the stack's endpoint, connecting with `server/discover` or `initialize`. A banner names the server, its version, the revision, the transport and the capabilities.
- Commands: `help`, `info`, `tools`, `call`, `resources`, `templates`, `read`, `prompts`, `prompt`, `complete`, `level` and `quit`. A command given after the options runs once, and the host exits with a status that says whether it succeeded. Without one, the host opens an interactive session that reads one command per line, from the keyboard or from a pipe.
- Questions: forms asked field by field. On 2026-07-28 the host sends the call again with the state and the answers; on 2025-11-25 it answers `elicitation/create`.
- On 2025-11-25: sampling replies typed by the user, roots from the configuration, log messages shown as they arrive, and `level`.
- Progress shown as it arrives during a call.
- `scripts/build.sh` builds the demo host with the server and packages it in `deploy/`. `docs/demo-host.md` describes it, and `docs/development.md` adds it to the layout, the deploy package and the tests.

## Impact

- New capability `demo-host`. `dev-environment` modifies its deploy package requirement.
- New dependencies: rmcp's features `client`, `transport-child-process` and `transport-streamable-http-client-reqwest`, enabled in the demo host's crate only; `rustyline`.
- The server and the service do not change.
