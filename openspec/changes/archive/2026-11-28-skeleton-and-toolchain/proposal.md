## Why

Stage 1 of the roadmap: the skeleton every later stage builds on. When it is done, both workspaces format, lint, type-check and test from one script, the whole stack starts with one command, and the domain stages only add features.

## What Changes

Three commits, each carrying its own change:

- `add-service-workspace` — the Bun workspace with the location service runtime (configuration, health, logging, shutdown), PostgreSQL in Compose for integration tests, and `scripts/test.sh`.
- `add-mcp-workspace` — the Cargo workspace with the MCP server runtime: configuration, stdio and Streamable HTTP transports with Origin validation, discovery for both protocol eras, health check, shutdown.
- `add-container-stack` — images for both apps, the full Compose stack, `scripts/up.sh`, `down.sh` and `build.sh`, and `VERSION` stamping.

## Impact

- New capabilities: `service-runtime`, `mcp-runtime`, `dev-environment`.
- Development needs Docker with Compose, Bun 1.x and Rust stable; running the stack needs only Docker.
- Out of scope: every domain endpoint, MCP tool, resource and prompt (stages 2 and 3).
