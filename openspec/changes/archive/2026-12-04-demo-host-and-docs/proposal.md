## Why

Stage 5, the last of the roadmap. Claude Code, the acceptance host, documents no support for sampling, logging, completion, resource subscriptions or progress, so until now only the integration tests have seen those features. A terminal host on the rmcp client shows every feature of the server, in either protocol era and over either transport, and its client drives the end-to-end tests through the whole stack. The README and the documentation then present the finished prototype: how it is built, what it offers over MCP, how to connect a host and what to ask it.

## What Changes

Four commits, each carrying its own change:

- `add-demo-host` — `mcp/crates/location-demo`, a terminal MCP host on the rmcp client. It connects over stdio, starting the server binary, or over Streamable HTTP, in 2026-07-28 or 2025-11-25. It runs one command given on its command line, or, without one, an interactive session of commands. It lists and calls tools, reads resources, gets prompts and completes their arguments, and shows progress. It answers elicitation forms in the terminal; on 2025-11-25 it also answers sampling with the user's typed reply, declares roots from its configuration and shows log messages. `scripts/build.sh` packages it in `deploy/`.
- `add-demo-host-tasks-and-subscriptions` — the Tasks extension declared on 2026-07-28, each task followed to its end with its status; Ctrl+C cancels a running call or task; subscriptions in both eras, with every change notification shown as it arrives.
- `add-mcp-e2e-tests` — MCP-level end-to-end tests: the Compose stack over Streamable HTTP and the packaged binary over stdio, each in both eras, driven through the demo host's client. They replace the MCP requests that the end-to-end group sends with curl.
- `add-documentation` — the README and the documents on architecture, MCP features, client setup and prompt examples. `docs/development.md` keeps what development needs. The last commit of the stage: it also marks stage 5 done in `openspec/ROADMAP.md` and archives this change.

## Impact

- New crate `location-demo`, with the binary of the same name and its configuration `config/location-demo.local.toml`; `deploy/` gains both. The server, the service and their configuration do not change.
- New capability `demo-host`. `dev-environment` gains the demo host in the deploy package and the MCP end-to-end tests.
- New dependencies: rmcp's client features and `rustyline`.
- The end-to-end group builds the demo host's tests and runs them against the stack it raises; its Bash checks of the stack itself stay.
- The reference sections of `docs/development.md` move to the new documents; the README loses its work-in-progress line.
