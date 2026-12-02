## Context

Stage 4 draws on a map what the tools of stage 3 return, through the MCP Apps extension. These facts shape it:

- **MCP Apps** is SEP-1865, the extension `io.modelcontextprotocol/ui`, stable at revision 2026-01-26; a draft follows it in the extension's repository.
	- A view is an HTML5 document served as a resource with a `ui://` URI and the MIME type `text/html;profile=mcp-app`. Its `_meta.ui` carries `csp` (`connectDomains`, `resourceDomains`, `frameDomains`, `baseUriDomains`), `permissions`, `domain` and `prefersBorder`, on the listing entry or on the read contents, the contents winning. Without `csp` the host allows inline scripts and styles, images from the document and `data:` only, and no connections. A server need not list its views.
	- A tool opens a view through `_meta.ui.resourceUri`. `_meta.ui.visibility` (`model`, `app`, both by default) can hide a tool from the model or from views.
	- The host renders the view in a sandboxed iframe and speaks JSON-RPC with it over `postMessage`. `ui/initialize` answers with the host context — the tool, theme, style variables, display mode, container dimensions, locale — and notifications bring the call's arguments, its result, its cancellation and changes of the context. The view may call the server's tools and read its resources through the host, update the model's context, send a message, open a link, ask for another display mode and report its size.
	- A client declares the extension among its capabilities' `extensions`, with the MIME types it renders; a server may declare it with empty settings. A host without it uses the tool's ordinary result, so every tool must answer with meaningful content.
	- A result's `structuredContent` and `_meta` reach the view; the stable revision says neither is added to the model's context.
- **Both eras.** 2026-07-28 adds `extensions` to both capability objects (SEP-2133). Its clients declare theirs in every request's `_meta`, under `io.modelcontextprotocol/clientCapabilities`, and read the server's in `server/discover`. 2025-11-25 clients carry the same `extensions` member in `initialize` by convention, since that revision's schema lacks it. No revision of MCP Apps speaks of 2026-07-28 itself, nor of a call answered with a task.
- **rmcp 3.12** has no MCP Apps support, but everything the extension needs: `extensions` in both capability types, `RequestContext::client_capabilities()` in both eras, `_meta` on tools, resources, resource contents and tool results, and free-form MIME types.
- **The SDK.** `@modelcontextprotocol/ext-apps` 2.0 (MIT) implements the view's side in its `App` class. It builds on the TypeScript MCP SDK packages `@modelcontextprotocol/core` and `@modelcontextprotocol/client` (Apache-2.0) and on zod 4. Its guide bundles a view into one HTML file with Vite; any bundler that inlines the scripts will do.
- **Hosts.** Claude Code does not render MCP Apps. Among the hosts that do, these reach a server on 127.0.0.1: MCPJam Inspector and the extension's reference `basic-host` over Streamable HTTP; VS Code with Copilot Chat, experimental and inline only; Claude Desktop, whose views of local servers are reported not to render in some versions, Windows included. claude.ai and ChatGPT reach public servers only. Few hosts document the revision they negotiate.
- **Tiles.** OpenStreetMap's standard tiles serve light use under the OSMF tile usage policy: visible attribution, a valid `Referer`, no bulk or offline use. Nothing documents whether a host's sandbox sends a `Referer` the policy accepts; the extension's own map example uses these tiles, with `https://*.openstreetmap.org` among its `resourceDomains`.

Sources:

- MCP Apps, revision 2026-01-26 and draft: https://github.com/modelcontextprotocol/ext-apps/tree/main/specification
- Extensions and their negotiation: https://modelcontextprotocol.io/extensions/overview, https://modelcontextprotocol.io/seps/2133-extensions
- MCP 2026-07-28: https://modelcontextprotocol.io/specification/2026-07-28/basic/lifecycle, https://modelcontextprotocol.io/specification/2026-07-28/changelog
- Hosts: https://modelcontextprotocol.io/extensions/client-matrix, https://modelcontextprotocol.io/extensions/apps/overview, https://code.visualstudio.com/api/extension-guides/ai/mcp, https://claude.com/docs/connectors/building/mcp-apps/getting-started, https://github.com/MCPJam/inspector
- The SDK and its map example: https://www.npmjs.com/package/@modelcontextprotocol/ext-apps, https://github.com/modelcontextprotocol/ext-apps/tree/main/examples/map-server
- Tiles and outline: https://operations.osmfoundation.org/policies/tiles/, https://www.naturalearthdata.com/about/terms-of-use/

Decisions that belong to one change live in its design; this file holds the ones that cut across.

## Decisions

### Commit order

1. The map view with the places: the plumbing on both sides and the simplest drawing, so every later commit can be tried in a host.
2. Measurements: geodesic paths and polygons.
3. Conversions: frames other than LLH, and batches whose points the result does not carry.
4. Interactions: requests from the view to its host, on top of the drawings.

### Where the view lives and how it ships

- `service/apps/map-view`, a browser app in the Bun workspace. It shares the workspace's toolchain — Biome, ESLint, `tsc`, `bun test` — its catalog and its lockfile. It computes geodesics and frame conversions with `@location-mcp/geodesy`, and takes the shapes of results from `@location-mcp/contracts` through type-only imports, so neither package's runtime dependencies reach the view.
- Bun, the project's bundler, bundles it into one self-contained document, `artifacts/map-view/map.html`: scripts, styles and the land outline inline, and the license notices of what it bundles in a comment. A short build script does the inlining that the SDK's guide leaves to a Vite plugin.
- The server embeds the document at compile time with `include_str!`. The binary, `deploy/` and the image carry the view without another file, and the view changes only with the build, as its cache hint says. A cargo build without the document fails, naming the missing file, so `scripts/build.sh`, the Cargo steps of `scripts/test.sh` and the MCP image's Dockerfile, through a Bun stage, build the view first.
- The alternative, reading the document at runtime from a configured path, would add a file to `deploy/` and the image, a configuration key, and failures that show only when a host opens the map.

### One view for every tool

- One UI resource, `ui://location-mcp/map`, opened by every tool but `describe_place`, the deprecated sampling tool. A host renders the view once per call, with that call's arguments and result.
- The view picks what to draw by the tool's name in the host context's `toolInfo`, and draws from the call's arguments and the result's structured content. Pure functions turn them into a scene — markers, paths and areas in latitude and longitude, with their labels — and a renderer draws the scene with Leaflet. A result the view does not recognize is not drawn.
- The results do not change: no view-only data in `_meta`, no new tool, and no app-only tool, which a host without the extension would show its model. The tools keep the default visibility, so the view may call them through its host.

### Both eras, every client

| | 2026-07-28 | 2025-11-25 | Client without the extension |
|---|---|---|---|
| Extension declared | in `server/discover` | in the `initialize` result | the same |
| `_meta.ui.resourceUri` on the tools | listed | listed | listed; the host ignores it |
| `ui://location-mcp/map` | read, `ttlMs` 300000 | read | read if asked |
| Tool results | unchanged | unchanged | unchanged |

- The server never reads the client's declaration of `io.modelcontextprotocol/ui`. One listing serves every client, so the listing's `public` cache scope stays true, and a host that does not know the metadata ignores it. The stable revision's advice to check the declaration before registering UI tools concerns tools that are useless without their view; these answer fully without it.
- The view never reaches the server itself: its tool calls and resource reads go through the host, in whatever era the host negotiated, and arrive as ordinary requests. The HTTP transport's Host and Origin checks are untouched.
- A batch answered with a task, as 2026-07-28 clients with the Tasks extension get it, lies outside what MCP Apps specifies: the view draws the result if the host delivers one.

### The MCP Apps surface

| Feature | Change |
|---|---|
| UI resource with `_meta.ui.csp`; the extension's declaration | `add-map-view` |
| `_meta.ui.resourceUri` on the tools | `add-map-view` (places), `add-measurement-drawings`, `add-conversion-drawings` |
| `ui/initialize` and the host context: tool, theme, style variables, display mode, dimensions | `add-map-view` |
| Tool input, tool result, cancellation, teardown, size changes | `add-map-view` |
| `resources/read` through the host | `add-conversion-drawings` |
| `tools/call` through the host, `ui/update-model-context`, `ui/request-display-mode`, `ui/open-link` | `add-map-interactions` |

Unused on purpose: `ui/message`, which would write in the user's name; `permissions`, which a map does not need; `domain`, whose form each host defines and which stdio servers lack; partial tool input, since the view draws results, not arguments being written.

### Basemap

- Leaflet 1.9 (BSD-2-Clause) draws raster tiles and vector layers without workers or `eval`, which suits the sandbox's CSP. MapLibre GL needs `blob:` workers that the extension's `csp` keys cannot grant, and OpenLayers weighs about twice as much even when tree-shaken.
- Tiles: OpenStreetMap's standard tiles from `https://tile.openstreetmap.org`, the one entry of the view's `resourceDomains`, with the attribution "© OpenStreetMap contributors". The view sets no referrer policy of its own.
- Beneath them, Natural Earth's land outline at 1:110m (public domain, from `world-atlas`, about 55 KB), so that coastlines remain under the drawings when a host blocks the tiles or the machine is offline. Markers are vector circles, so the view loads no marker images.
- Web Mercator shows latitudes up to about ±85°: a point beyond is drawn at the map's edge, and its popup gives its true coordinates.

### Security

- The view renders every string from a call — names, descriptions, tags, error texts — as text, never as markup: labels and popups are DOM nodes built from text, never HTML strings.
- The view's `csp` declares the tile host and nothing else, so the view opens no connection of its own.
- Tile requests tell OpenStreetMap which area a user looks at; the development guide says so.
- No new port, listener or configuration. The host's sandbox, not the server, confines the view.

### Verification

- Automated: the view's pure parts and its controller in `bun test`; the server's surface in the Rust integration tests in both eras, each with a client that declares the extension and one that does not.
- By hand: the drawings in a host that renders MCP Apps, MCPJam Inspector over Streamable HTTP, in both eras where it offers them; the development guide says how. Claude Code, the acceptance host for everything else, confirms that the tools answer as before in both eras.

### Tests

- View (`service/apps/map-view/test/unit`): scenes from fixtures of arguments and structured content, per tool; the geometry against `@location-mcp/geodesy`; the controller against mocked host and renderer interfaces; the text-only labels and popups against a DOM from happy-dom.
- Server: unit tests of the view's resource contents and the tool metadata; integration tests in both eras of the listing, the capabilities, the read with its cache hints, and equal results whether or not the client declares the extension; the insta snapshots of the tool listings and the capabilities.
- The document: the view's build fails when the document references anything but `data:` URLs and the tile host, or exceeds 1 MiB.

### Specs in this stage

`add-map-view` adds the capability `mcp-map-view`, and each later change adds its own requirements to it. `add-map-view` also modifies the cache hints requirement of `mcp-resources` and adds the view's build to `dev-environment`.

## Risks

- [A host renders no view of a local server, as reported for Claude Desktop] → the map is verified in MCPJam Inspector, and the development guide names the hosts it was verified in.
- [A host omits `toolInfo`, which the host context makes optional] → the view shows the map with a message and draws nothing; the verification host shows whether it sends one.
- [OpenStreetMap refuses tiles for the sandbox's `Referer`] → the land outline keeps the drawings readable, and the guide says what blocked tiles look like.
- [A host gives the view no result for a call answered with a task] → the result reaches the model as before; only the drawing is missing.
- [The SDK, zod, Leaflet and the outline make a large document] → the build reports its size and fails above 1 MiB, and a 2026-07-28 host may cache it for five minutes.
