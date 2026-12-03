## Context

The umbrella (`map-view`) fixes where the view lives and how it ships, the one UI resource, the eras, the basemap, the security rules and the tests. This change builds the view's skeleton and the server's side, and draws the places.

## Decisions

### The view's parts

`service/apps/map-view/src`:

- `scenes/`: the `Scene` model — markers, paths and areas in latitude and longitude, with text labels and popup lines, and messages — and one pure function per tool family that turns a call's arguments and structured content into a scene, or into nothing when the content lacks a field the view needs. `scenes/index.ts` maps a tool's name to its function. This change brings `scenes/places.ts`.
- `geometry/`: pure geodesic geometry over `@location-mcp/geodesy`. This change brings the geodesic circle: the points that `geodesicDirect` reaches at the radius every 5 degrees of azimuth, 72 vertices, with longitudes kept continuous around the center so that a circle across the antimeridian is drawn in one piece.
- `host/`: `ViewHost`, the interface of what the view uses of its host, and `AppViewHost`, its implementation over the SDK's `App`: connecting, the host context and its changes, the call's arguments, result and cancellation, and teardown. Later changes add the requests.
- `map/`: `MapRenderer`, the interface of drawing, and `LeafletRenderer`, its implementation: the map, the tile and outline layers, the scene layer, messages, theme and fitting. `map/content.ts` builds labels and popups as DOM nodes from text.
- `controller.ts`: `MapController`, which depends on `ViewHost` and `MapRenderer`. It keeps the call's arguments, builds the scene of the result for the tool in the host context, and has it drawn; it shows a message for an error result, a cancelled call, an unknown tool and content it cannot draw. Before drawing, `scenes/align.ts` moves every shape by whole turns of longitude into the narrowest band that holds them all: the band begins after the widest gap between the scene's longitudes, a path or an area moves as a whole, and places on both sides of the antimeridian end up next to each other instead of at the two edges of the world.
- `main.ts`: the composition root. It registers the three classes in an Awilix container, as the service does, and starts the controller. Its first import, `zod-config.ts`, makes zod's parsers jitless before any module builds a schema, the SDK's included: otherwise zod tries `new Function` while building an object schema, which the host's script policy forbids and reports as a CSP violation.

Classes depend on interfaces; the scenes and the geometry are pure functions, tested directly. The scenes read arguments and structured content through zod schemas of their own, since zod ships with the SDK anyway; a `null` that an output schema allows reads as absent. `@location-mcp/contracts` is a development dependency, used for types only. `AppViewHost` listens with `addEventListener`, since the SDK deprecates its `on…` setters for every notification but teardown.

### Handshake and host context

The `App` is created with `autoResize` on, so the SDK reports size changes, and its handlers are registered before `connect()`, as the SDK requires of one-shot notifications. The controller applies the host context at connection and at each change: the theme, `light` or `dark`, as a class on the document; the host's style variables as CSS custom properties, through the SDK's helper; and the container dimensions. Inline, the map is 400 CSS pixels high, or as high as the container when the host fixes its height; in any other display mode it fills the container. A change of display mode or dimensions makes Leaflet recompute its size and keeps the drawing.

The call's arguments arrive before its result; partial arguments are ignored. On teardown the view removes the map and answers.

### Places

- `list_places`: a marker per item of the page. The popup gives the name, the latitude and longitude in degrees to six decimals, the height in meters, the description and the tags. When the result has `nextCursor`, a note says that more places follow: the view draws the page the call returned.
- `find_nearby_places`: the search point from the arguments, the search radius as a geodesic circle around it, and a marker per item, its popup giving the distance.
- `create_place` and `update_place`: the place.
- `delete_place`: the place, hollow and labeled as deleted when `deleted` is true.
- An empty page draws nothing, and an empty search only its area, each with a message that no places were found.

The view fits the map to what it draws, with a padding, and zooms in no further than level 16 for a single point. Distances read in meters to the millimeter below 1 km, and in kilometers to the meter above.

### Basemap and markers

The tile layer requests `https://tile.openstreetmap.org/{z}/{x}/{y}.png` up to zoom 19, with the attribution "© OpenStreetMap contributors". The land outline is `world-atlas`'s `land-110m.json`, which the build inlines and `topojson-client` turns into GeoJSON at start; it lies beneath the tiles in a neutral fill. Markers are `circleMarker`s on Leaflet's canvas renderer, so no marker image is loaded and the thousands of points of later batch drawings stay fast. The build inlines Leaflet's few control images as `data:` URLs.

### The build

`apps/map-view/build.ts`, the app's `build` script, runs `Bun.build` for the browser, minified, without source maps, on two entries: `src/main.ts`, and `src/styles.css`, which imports Leaflet's stylesheet, since TypeScript rejects a CSS import in code. Two small plugins prepare what the bundle takes from Leaflet: one inlines its PNG files as data URLs, which Bun's `dataurl` loader does not do inside CSS; the other replaces Leaflet's default attribution prefix, a link to its website that the view never shows, and fails the build when it no longer finds it. The build writes `artifacts/map-view/map.html`: the HTML template with the script and the styles inline, the outline as JSON in a `<script type="application/json">` element, and a comment holding the license texts of the packages the bundle's metafile names, each text once, and the outline's terms. It fails when the document holds a `src`, `href` or `url()` that is neither a `data:` URL, nor a fragment of the document itself, nor under `https://tile.openstreetmap.org/`, and when the document exceeds 1 MiB; it prints the document's size.

`scripts/lib/common.sh` gains `build_map_view`, which requires Bun, installs the workspace with `--frozen-lockfile` and runs the build. `scripts/build.sh` calls it before cargo, and `scripts/lib/test-mcp.sh` before each Cargo step, since each step runs in its own subshell. The MCP image's Dockerfile gains a first stage, from `oven/bun:1`, that builds the view from `service/`; the build stage copies the document to `/src/artifacts/map-view/` before cargo runs.

### The server

- `location-mcp-server/src/view.rs`: `MAP_VIEW_URI`, `ui://location-mcp/map`; the document, through `include_str!` from `artifacts/map-view/map.html`; the `ResourceContents` of a read — the text, the `mimeType` `text/html;profile=mcp-app`, and `_meta.ui.csp.resourceDomains` `["https://tile.openstreetmap.org"]`; and the tool metadata `{"ui": {"resourceUri": "ui://location-mcp/map"}}`. The `_meta.ui` sits on the read contents, where the specification gives it precedence, since the resource is not listed.
- `read_resource` answers `MAP_VIEW_URI` from `view.rs` with `ttlMs` 300000 and scope `public`, and passes every other URI to `resources::read`, where a `ui://` URI is malformed like any URI outside the templates: `-32602` with `data.uri`.
- `Definition` gains `opens_map`, and `declare` adds the metadata to the tools that set it, here the five place tools.
- `get_info` adds `io.modelcontextprotocol/ui`, with empty settings, to the capabilities' `extensions` next to the Tasks extension, so `initialize` and `server/discover` both declare it.

### Tests

- View, `test/unit` mirroring `src`:
	- each place scene from fixtures shaped like the tools' results: a page with and without `nextCursor`, an empty page, a search with places, a created, an updated and a deleted place, and content missing a field;
	- the circle's vertices at the radius by `geodesicInverse`, within a millimeter;
	- the controller against mocks of `ViewHost` and `MapRenderer`: a result drawn for the tool of the host context, the text of an `isError` result, a cancellation, an unknown tool, and a theme change applied without a redraw;
	- `map/content.ts` against happy-dom: a name holding markup appears as text and creates no element.
- Server unit tests: the read contents and the tool metadata.
- Server integration tests, in both eras, each with a client that declares the extension and one that does not:
	- the five place tools carry the metadata and the other tools none, and the listings of both clients are equal;
	- the capabilities declare the extension;
	- the read returns one content with the MIME type, a document that starts with `<!DOCTYPE html>`, and the `csp`; on 2026-07-28 with `ttlMs` 300000 and scope `public`;
	- the document's tile URL lies under the declared domain;
	- `ui://location-mcp/globe` answers `-32602` with `data.uri`, and `resources/list` holds no `ui://` URI;
	- `find_nearby_places` answers both clients alike.
- Snapshots: the two tool listings gain the metadata, and the capabilities the extension.

## Dependencies

| Package | Why |
|---|---|
| `@modelcontextprotocol/ext-apps` (MIT) | The view's side of MCP Apps: handshake, host context, notifications, requests to the host and size reports; the extension's reference implementation |
| `@modelcontextprotocol/core`, `@modelcontextprotocol/client` (Apache-2.0) | Peers the SDK requires, bundled with it; their license texts go into the document |
| `leaflet` (BSD-2-Clause) | The map: raster tiles, vector layers, popups and fitting, without workers or `eval` |
| `world-atlas` (ISC; Natural Earth data, public domain) | The 1:110m land outline beneath the tiles |
| `topojson-client` (ISC) | Turns the outline's TopoJSON into GeoJSON in the view |
| `@types/leaflet`, `@types/topojson-client` (MIT, dev) | Types for the strict TypeScript configuration |
| `happy-dom` (MIT, dev) | A DOM for the unit tests of the text-only labels and popups |

All enter the workspace catalog at their latest stable release; `awilix`, and `zod`, which the SDK takes as a peer, are already there. Leaflet 2.0 is still a beta, so 1.9 is the latest stable line. No crate is added.

## Risks

- [The server crate depends on a file that another toolchain writes] → `include_str!` names the missing file, every script that compiles the server builds the view first, and the development guide says so for `cargo run`.
- [The tile URL in the view and the domain in the `csp` drift apart] → an integration test checks the document's tile URL against the declared domain.
