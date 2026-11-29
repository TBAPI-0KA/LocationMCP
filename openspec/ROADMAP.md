# Roadmap

Each stage is an OpenSpec change on its own branch, approved before implementation and merged into `main` with `--no-ff` when complete.

| Stage | Branch | Delivers | Status |
|---|---|---|---|
| 0 | `main` | Repository conventions, license, OpenSpec scaffold, project spec, this roadmap | Done |
| 1 | `feature/skeleton-and-toolchain` | Bun and Cargo workspaces with formatting, lint, type checks and tests wired; Dockerfiles and Compose; configuration loading; health endpoints; `scripts/` (`up`, `down`, `build`, `test`); `VERSION` stamping; development guide | Done |
| 2 | `feature/location-service` | Geodesy and coordinate conversion (single, and batch jobs with progress), distance, destination and area, places with nearby search, event stream, OpenAPI | In progress |
| 3 | `feature/mcp-server` | Dual-era MCP server: tools, resources, prompts, completion, elicitation, tasks and progress, subscriptions, legacy sampling, roots and logging, stdio and Streamable HTTP; sample coordinate files; Claude Code project configuration | Planned |
| 4 | `feature/map-view` | Interactive map through the MCP Apps extension: places, converted points and measurements drawn in hosts that support it, plain results everywhere else | Planned |
| 5 | `feature/demo-host-and-docs` | Terminal demo host on the rmcp client, MCP-level end-to-end tests, README and documentation: architecture, MCP features, client setup, prompt examples | Planned |
