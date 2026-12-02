## Why

The map's plumbing on both sides of the protocol, with its first drawing: the saved places. After this commit a host that renders MCP Apps shows a map with the result of every place tool, and the later commits of the stage add drawings and interactions only.

## What Changes

- `service/apps/map-view`, the view. It connects to its host through `@modelcontextprotocol/ext-apps`, follows the host's theme, style variables and container, and draws over OpenStreetMap tiles and a bundled land outline. Its build writes one self-contained HTML document to `artifacts/map-view/map.html`.
- Places drawn for `list_places`, `find_nearby_places` (with the search point and radius), `create_place`, `update_place` and `delete_place`.
- The server embeds the document and serves it as `ui://location-mcp/map`, of type `text/html;profile=mcp-app`, with `_meta.ui.csp` naming the tile host, and with `ttlMs` 300000 for 2026-07-28 clients. It declares `io.modelcontextprotocol/ui`, and the five place tools carry `_meta.ui.resourceUri`.
- `scripts/build.sh`, the Cargo steps of `scripts/test.sh` and the MCP image build the view before the server.
- `docs/development.md` describes the map view, the host it is verified in, and Bun as a prerequisite of the MCP build; `openspec/project.md` names the view among the components and in the layout.

## Impact

- New capability `mcp-map-view`. `mcp-resources` modifies its cache hints requirement, and `dev-environment` gains the map view's build.
- New npm dependencies: `@modelcontextprotocol/ext-apps` with its peers `@modelcontextprotocol/core` and `@modelcontextprotocol/client`, `leaflet`, `world-atlas` and `topojson-client`; for development `@types/leaflet`, `@types/topojson-client` and `happy-dom`. `awilix` and `zod` come from the catalog. No new crate.
- The tool listing snapshots and the capabilities snapshot change; tool results do not.
- Building the MCP server needs Bun, which its integration tests already need.
