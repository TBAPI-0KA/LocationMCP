## 1. The view

- [x] 1.1 `service/apps/map-view`: `package.json` with `build` and `check:types`, `tsconfig.json` with the DOM library for `src` and Bun's types for `test`, and the new packages in the workspace catalog
- [x] 1.2 `src/scenes/` with the `Scene` model, `scenes/index.ts` and `scenes/places.ts`, and `src/geometry/` with the geodesic circle; unit tests for each place tool, an empty page, `nextCursor`, the deleted marking, content missing a field, and the circle's radius
- [x] 1.3 `src/host/`: `ViewHost` and `AppViewHost` over the SDK's `App`, with the handlers registered before `connect()` and `autoResize` on
- [x] 1.4 `src/map/`: `MapRenderer` and `LeafletRenderer` with the tiles, the attribution, the land outline, canvas circle markers, messages, theme, inline height and fitting; `map/content.ts` with unit tests against happy-dom
- [x] 1.5 `src/controller.ts`, and `src/main.ts` with the Awilix container; unit tests of the controller against mocked `ViewHost` and `MapRenderer`
- [x] 1.6 `build.ts`: the document in `artifacts/map-view/map.html` with everything inline and the license notices, the checks of its references and size, and its size printed

## 2. The server

- [x] 2.1 `src/view.rs`: the URI, the embedded document, the read contents with `_meta.ui.csp`, and the tool metadata; unit tests
- [x] 2.2 `read_resource` serves the view with `ttlMs` 300000 and scope `public`; other `ui://` URIs answer `-32602` with `data.uri`
- [x] 2.3 `Definition::opens_map`, set for the five place tools, and the metadata added in `declare`
- [x] 2.4 `io.modelcontextprotocol/ui` among the extensions in `get_info`
- [x] 2.5 Integration tests in both eras, each with a client that declares the extension and one that does not, as design.md lists them; the updated snapshots of the tool listings and the capabilities

## 3. Build

- [x] 3.1 `build_map_view` in `scripts/lib/common.sh`, called by `scripts/build.sh` and before each Cargo step of `scripts/lib/test-mcp.sh`
- [x] 3.2 `mcp/Dockerfile`: the Bun stage that builds the view, copied into the build stage before cargo runs

## 4. Documentation

- [x] 4.1 `docs/development.md`: Bun among the prerequisites of the MCP build; `apps/map-view` in the layout; a section "The map view" — what it draws, the hosts that render it and the one it is verified in, with the steps to try it there, the tiles and what they reveal, and the outline; building the view before `cargo run`; the view's tests and the changed snapshots
- [x] 4.2 `openspec/project.md`: the map view among the components and in the layout

## 5. Verify

- [x] 5.1 `scripts/test.sh` passes, the end-to-end group included
- [x] 5.2 In MCPJam Inspector over Streamable HTTP, in both eras where it offers them: each place tool draws as specified, the theme follows the host, and the tiles load or the outline shows
- [x] 5.3 In Claude Code, in both eras: the place tools answer as before
