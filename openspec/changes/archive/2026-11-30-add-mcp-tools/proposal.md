## Why

The tools are what a model reaches the location service through. With the client in place, the server can convert coordinates, measure geodesics and manage places for any MCP host, and Claude Code can be pointed at it from the repository root, so every later commit of the stage can be tried there.

## What Changes

- Nine tools: `convert_coordinates`, `measure_distance`, `find_destination`, `measure_area`, `list_places`, `find_nearby_places`, `create_place`, `update_place` and `delete_place`, with input and output schemas, annotations and descriptions written for a model.
- Failures become results with `isError` and short, fixed texts: validation problems as one line per invalid argument, 404 and 409 as sentences naming the place, an unreachable service as one sentence. Protocol errors stay for unknown tools and arguments of the wrong shape.
- Server instructions rewritten to state the conventions and which tool to use when.
- `LocationMcpServer` takes an `Arc<dyn LocationService>`; the binary reads a `[service]` section (`url`, `request_timeout_ms`), builds the HTTP client and starts and serves even when the service is down.
- Cache hints for `tools/list` and `server/discover` on 2026-07-28.
- `.mcp.json` at the repository root with the HTTP and the stdio server, and a section in `docs/development.md` on using the server from Claude Code.

## Impact

- New capability: `mcp-tools`. `mcp-runtime` gains discovery caching and the location service connection; `dev-environment` gains the Claude Code project configuration.
- Both MCP configuration files gain the `[service]` section; a configuration without it is rejected.
- The handler's constructor changes, so the tests of stage 1 that build it are updated.
- New dependencies: `insta`, `schemars` (through rmcp), `serde_path_to_error`, and `url` for reading the service URL; the client crate's `mocks` feature in dev-dependencies.
- A snapshot of the tool listing pins the surface.
