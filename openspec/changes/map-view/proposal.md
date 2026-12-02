## Why

Stage 4 of the roadmap: the results of the tools, drawn on an interactive map in hosts that render MCP Apps. Such a host shows saved places, converted points and measurements where they lie on the Earth, next to the result a model reads; every other host gets the same results without the map. The stage exercises the MCP Apps extension from both sides: a UI resource and tool metadata on the server, and a view that talks to its host.

## What Changes

Four commits, each carrying its own change:

- `add-map-view` — the map view: a TypeScript app in the Bun workspace, bundled by Bun into one HTML document that the server embeds and serves as the UI resource `ui://location-mcp/map`. The server declares the `io.modelcontextprotocol/ui` extension, and the place tools open the map. The view follows the host's theme and size and draws on OpenStreetMap tiles over a bundled land outline. `scripts/` and the MCP image build the view before the server.
- `add-measurement-drawings` — distances, destinations and areas, drawn along geodesics.
- `add-conversion-drawings` — converted points, single and batch, drawn where they lie whatever their frame; the points of large batches read through the host.
- `add-map-interactions` — what the view asks of its host: the places near a point the user picks, the user's selection in the model's context, full screen, and the tile attribution's link.

## Impact

- New app `service/apps/map-view`. The server crate embeds its build and serves it; building the MCP server needs Bun from this stage on.
- New capability `mcp-map-view`. `mcp-resources` gains the cache hint of the map view, and `dev-environment` the view's build.
- Every tool but `describe_place` opens the map, so the tool listing snapshots change, and so does the capabilities snapshot. Tool results do not change, and no tool is added.
- The view loads map tiles from OpenStreetMap inside the host. The server opens no new connection, listens on nothing new and reads no new configuration.
- Out of scope: the demo host and the MCP-level end-to-end tests (stage 5). Claude Code does not render MCP Apps, so the map is verified by hand in a host that does.
