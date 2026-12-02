## Why

Stage 3 of the roadmap, and the point of the prototype: the MCP server in front of the location service. When it is done, an MCP host — Claude Code first — converts coordinates, measures geodesics and manages places through tools, reads places and jobs as resources and follows their changes, runs batch conversions of coordinate files while watching their progress, and is asked for what a request lacks. All of it works over stdio and Streamable HTTP, for clients of revision 2026-07-28 and of 2025-11-25.

## What Changes

Seven commits, each carrying its own change:

- `add-service-client` — `mcp/crates/location-client`: the service's REST API and event stream behind traits, tested against a real service instance that `scripts/test.sh` starts on port 43263.
- `add-mcp-tools` — conversion, measurement and place tools with structured output, the `[service]` configuration, and the Claude Code project configuration in `.mcp.json`.
- `add-mcp-resources` — places and jobs as resources and resource templates with completion, and subscriptions in both eras fed by the service's event stream.
- `add-batch-conversions` — `convert_points`, and `convert_file` over CSV and GeoJSON files from allowlisted directories. They run as Tasks for 2026-07-28 clients that support the extension, and as calls with progress notifications otherwise. Sample files go in `samples/`.
- `add-mcp-prompts` — three prompts with argument completion over frames, places and files.
- `add-elicitation` — asking for a missing ENU origin and confirming deletions: MRTR with sealed request state for 2026-07-28, server requests for 2025-11-25.
- `add-legacy-features` — sampling, roots and logging for clients of earlier revisions only, documented as deprecated by SEP-2577.

## Impact

- New crate `location-client`. `location-mcp-server` gains the MCP surface, and the binary gains the configuration sections `[service]`, `[files]` and `[tasks]` and the optional `[request_state]`.
- New capabilities: `service-client`, `mcp-tools`, `mcp-resources`, `mcp-batch-conversions`, `mcp-prompts`, `mcp-elicitation`, `mcp-legacy-features`.
- `mcp-runtime` gains the service connection and discovery caching. `dev-environment` gains the test service instance, the Claude Code configuration and the samples mount.
- Port 43263 is taken by the service instance of the MCP integration tests; 43264–43269 stay reserved. From this stage on, the MCP integration group needs Bun and the test database.
- The MCP server starts without the service and reports it as unavailable in tool results until it answers.
- Out of scope: the map view (stage 4), and the demo host with MCP-level end-to-end tests (stage 5).
