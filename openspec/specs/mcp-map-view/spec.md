# mcp-map-view Specification

## Purpose
The map that hosts rendering MCP Apps show with the results of the tools: the UI resource the server serves and the extension it declares, the tools that open the map, and the view in its host — what it draws, how it follows the host, what it loads. Hosts without the extension get the same results without the map.

## Requirements

### Requirement: Map view resource

The server SHALL serve the map view as the resource `ui://location-mcp/map`. Reading it SHALL return one text content with the MIME type `text/html;profile=mcp-app` that holds the view's HTML5 document and carries `_meta.ui.csp`, whose `resourceDomains` SHALL be `https://tile.openstreetmap.org` alone and which SHALL declare no other domains. The content SHALL be the same in both eras, and `resources/list` SHALL NOT list the resource.

#### Scenario: Read

- **WHEN** a client reads `ui://location-mcp/map`
- **THEN** the result holds one text content with the MIME type `text/html;profile=mcp-app`, whose text starts with `<!DOCTYPE html>`
- **AND** its `_meta.ui.csp` has `resourceDomains` `["https://tile.openstreetmap.org"]` and no `connectDomains`, `frameDomains` or `baseUriDomains`

#### Scenario: Both eras

- **WHEN** a 2026-07-28 client and a 2025-11-25 client read `ui://location-mcp/map`
- **THEN** both receive the same content

#### Scenario: Not listed

- **WHEN** a client lists the resources
- **THEN** no listed URI starts with `ui://`

#### Scenario: Unknown view

- **WHEN** a client reads `ui://location-mcp/globe`
- **THEN** the server answers `-32602` with `data.uri` equal to the URI

### Requirement: MCP Apps extension

The server SHALL declare the extension `io.modelcontextprotocol/ui`, with empty settings, among the `extensions` of its capabilities, both in the `initialize` result and in `server/discover`.

#### Scenario: Discovery

- **WHEN** a 2026-07-28 client calls `server/discover`
- **THEN** the capabilities' `extensions` include `io.modelcontextprotocol/ui` with an empty object

#### Scenario: Handshake

- **WHEN** a client initializes with 2025-11-25
- **THEN** the capabilities' `extensions` include `io.modelcontextprotocol/ui` with an empty object

### Requirement: Tools that open the map

A tool that draws on the map SHALL carry `_meta.ui.resourceUri` `ui://location-mcp/map` in the tool listing and SHALL NOT restrict its `_meta.ui.visibility`. `list_places`, `find_nearby_places`, `create_place`, `update_place` and `delete_place` SHALL draw on the map; `describe_place` SHALL NOT. The tool listing SHALL be the same whether or not the client declares `io.modelcontextprotocol/ui`.

#### Scenario: Place tool

- **WHEN** a client lists the tools
- **THEN** `list_places` carries `_meta.ui.resourceUri` `ui://location-mcp/map` and no `_meta.ui.visibility`

#### Scenario: Same listing for every client

- **WHEN** a client that declares `io.modelcontextprotocol/ui` and a client that does not list the tools in the same era
- **THEN** the two listings are equal

#### Scenario: Sampling tool

- **WHEN** a legacy client that declared sampling lists the tools
- **THEN** `describe_place` carries no `_meta.ui`

### Requirement: Same results with or without the map

Every tool SHALL answer with the same content and structured content whether or not the client declares `io.modelcontextprotocol/ui`, so that a host without the extension gets the whole result.

#### Scenario: Client without the extension

- **WHEN** a client that declares the extension and a client that does not call `find_nearby_places` with the same arguments
- **THEN** both results hold the same content and structured content

### Requirement: Self-contained document

The view's document SHALL carry inline everything it runs — scripts, styles and the land outline — SHALL load nothing from the network but map tiles from the domain its `csp` declares, SHALL run without `eval`, which the default script policy of MCP Apps forbids, and SHALL carry the license notices that the packages and data it bundles require.

#### Scenario: No external code

- **WHEN** the document is read
- **THEN** every `src`, `href` and `url()` in it is a `data:` URL, a fragment of the document itself, or lies under `https://tile.openstreetmap.org/`

#### Scenario: No eval

- **WHEN** a host renders the view under the default script policy of MCP Apps, which has no `'unsafe-eval'`
- **THEN** the host reports no CSP violation

#### Scenario: License notices

- **WHEN** the document is read
- **THEN** it holds the license texts of Leaflet, of the MCP Apps SDK and of the MCP SDK packages it bundles

### Requirement: View lifecycle

The view SHALL connect to its host with the MCP Apps handshake. When the host delivers the result of the call that opened the view, the view SHALL draw it from the tool named in the host context, the call's arguments and the result's structured content. For a result with `isError` the view SHALL show the result's text and draw nothing; for a cancelled call, a tool it does not know, or structured content without the fields it needs, it SHALL draw nothing and say why.

#### Scenario: Result drawn

- **WHEN** the host delivers the arguments and the result of a `list_places` call
- **THEN** the view draws the places of the result

#### Scenario: Error result

- **WHEN** the result has `isError` true
- **THEN** the view shows the result's text and draws nothing

#### Scenario: Cancelled call

- **WHEN** the host reports that the call was cancelled
- **THEN** the view says that the call was cancelled and draws nothing

#### Scenario: Unrecognized content

- **WHEN** the structured content of a place tool lacks the places' coordinates
- **THEN** the view draws nothing and says that it cannot draw the result

### Requirement: Host theme and size

The view SHALL follow the theme and the style variables of the host context, at connection and at each change, without redrawing. Inline it SHALL be 400 CSS pixels high, or as high as the container when the host fixes the container's height, and in any other display mode it SHALL fill the container. It SHALL report its size changes to the host.

#### Scenario: Dark host

- **WHEN** the host context's theme changes from `light` to `dark`
- **THEN** the view's controls and popups turn dark, and the drawing stays as it was

#### Scenario: Fixed container

- **WHEN** the host context fixes the container's height at 600 pixels
- **THEN** the map is 600 pixels high

### Requirement: Basemap

The map SHALL show OpenStreetMap's standard tiles with the attribution "© OpenStreetMap contributors", over Natural Earth's 1:110m land outline from the document, so that the coastlines show when no tile loads.

#### Scenario: Tiles blocked

- **WHEN** the host blocks every request to the tile host
- **THEN** the map shows the land outline beneath the drawing

#### Scenario: Attribution

- **WHEN** the map is shown
- **THEN** its attribution reads "© OpenStreetMap contributors"

### Requirement: Place drawings

For the place tools the view SHALL draw each place of the result as a marker at its latitude and longitude, labeled with its name, with a popup that gives its coordinates, height, description and tags. For `find_nearby_places` it SHALL also draw the search point and the search radius as a geodesic circle, and give each place's distance; for `delete_place` it SHALL mark the place as deleted when `deleted` is true. The view SHALL fit the map to what it draws.

#### Scenario: Page of places

- **WHEN** `list_places` returns three places
- **THEN** the map shows three markers labeled with the places' names, and is fitted to them

#### Scenario: Nearby search

- **WHEN** `find_nearby_places` returns two places within a radius of 5,000 m
- **THEN** the map shows the search point, a circle whose points lie 5,000 m from it along the geodesic, and two markers whose popups give their distances

#### Scenario: Deleted place

- **WHEN** `delete_place` answers `deleted` true
- **THEN** the place's marker shows it as deleted

#### Scenario: No places

- **WHEN** `find_nearby_places` returns no places
- **THEN** the map shows the search area and says that no places were found

### Requirement: Drawings across the antimeridian

The view SHALL draw the shapes of one result within the narrowest band of longitudes that holds them all, so that shapes on both sides of the antimeridian appear next to each other and the map fits them; their popups SHALL give their true coordinates.

#### Scenario: Places on both sides

- **WHEN** `list_places` returns places at longitude 179.5 and -179.5
- **THEN** the map shows them one degree apart and fits them, and their popups give the longitudes 179.5 and -179.5

### Requirement: Strings as text

The view SHALL render every string from a call's arguments or result — names, descriptions, tags, error texts — as text, never as markup.

#### Scenario: Markup in a name

- **WHEN** a place's name is `<img src=x onerror=alert(1)>`
- **THEN** its label and popup show those characters, and no element is created from them
