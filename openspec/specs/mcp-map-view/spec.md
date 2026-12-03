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

### Requirement: Measurement tools on the map

`measure_distance`, `find_destination` and `measure_area` SHALL open the map.

#### Scenario: Listing

- **WHEN** a client lists the tools
- **THEN** `measure_distance`, `find_destination` and `measure_area` carry `_meta.ui.resourceUri` `ui://location-mcp/map`

### Requirement: Distance drawing

For `measure_distance` the view SHALL draw both points and the geodesic between them, labeled with the distance and its method, and SHALL give the initial and final azimuths where the result has them.

#### Scenario: Distance

- **WHEN** `measure_distance` measures between two points
- **THEN** the map shows both points and the geodesic between them, labeled with the result's distance and method

#### Scenario: Method without azimuths

- **WHEN** `measure_distance` measures by `chord`, and the result has no azimuths
- **THEN** the map shows the same points and path, labeled with the chord distance, and no azimuth

### Requirement: Destination drawing

For `find_destination` the view SHALL draw the origin, the destination and the geodesic from one to the other, labeled with the distance and the initial and final azimuths.

#### Scenario: Destination

- **WHEN** `find_destination` travels 100,000 m at azimuth 90 from an origin
- **THEN** the map shows the origin, the result's destination and the geodesic between them, labeled with 100 km, the azimuth 90 and the result's final azimuth

### Requirement: Area drawing

For `measure_area` the view SHALL draw the polygon through the vertices, with geodesic edges, labeled with the area and the perimeter.

#### Scenario: Area

- **WHEN** `measure_area` measures four vertices
- **THEN** the map shows a polygon through the four vertices with geodesic edges, labeled with the result's area and perimeter

### Requirement: Geodesic paths

Every path the view draws SHALL follow the geodesic on the WGS 84 ellipsoid between its ends, with drawn vertices at most 100 km apart, and SHALL keep its longitudes continuous, so that a path across the antimeridian takes the short way.

#### Scenario: Antimeridian

- **WHEN** `measure_distance` measures between latitude 0, longitude 170 and latitude 0, longitude -170
- **THEN** the path spans 20 degrees of longitude across 180, not 340 degrees across 0

#### Scenario: Long path

- **WHEN** the view draws a path 10,000 km long
- **THEN** consecutive vertices lie at most 100 km apart, and each lies on the geodesic within a millimeter

### Requirement: Conversion drawings

`convert_coordinates`, `convert_points` and `convert_file` SHALL open the map. The view SHALL draw each converted point at its geodetic position, taken from the LLH side of the conversion, or computed from its ECEF side, or from its ENU side with the origin of the call or of the batch job. It SHALL draw the origin of an ENU conversion, SHALL give in each point's popup its coordinates in the frames the call carries, and SHALL leave out, counted in a message, a point it cannot place.

#### Scenario: Listing

- **WHEN** a client lists the tools
- **THEN** `convert_coordinates`, `convert_points` and `convert_file` carry `_meta.ui.resourceUri` `ui://location-mcp/map`

#### Scenario: LLH to ECEF

- **WHEN** `convert_coordinates` converts an LLH point to ECEF
- **THEN** the map shows a marker at the LLH point, whose popup gives the LLH and the ECEF coordinates

#### Scenario: ECEF to ENU

- **WHEN** `convert_coordinates` converts an ECEF point to ENU with an origin
- **THEN** the map shows a marker at the ECEF point's geodetic position and a marker at the origin

#### Scenario: File to ENU with an origin asked of the user

- **WHEN** `convert_file` converts an LLH file to ENU, and the user gave the origin in answer to a question
- **THEN** each point is drawn where its ENU coordinates place it around the job's origin

#### Scenario: No origin known

- **WHEN** `convert_coordinates` converts an ENU point to ENU and its arguments carry no `origin`
- **THEN** the view draws nothing and says that it cannot place the point

### Requirement: Large batches on the map

The view SHALL draw the points of a batch whose structured content carries them. For a batch whose structured content does not, the view SHALL read `location://jobs/{id}/result` through the host and draw every point when the host relays resource reads; otherwise, or when the read fails, it SHALL draw no point and name that URI.

#### Scenario: Small batch

- **WHEN** `convert_points` converts 40 LLH points to ECEF
- **THEN** the map shows 40 markers at the input points

#### Scenario: Large batch

- **WHEN** `convert_file` converts `samples/grid-1000.csv` and the host relays resource reads
- **THEN** the view reads `location://jobs/{id}/result` through the host, and the map shows 1,000 points

#### Scenario: Host without resource reads

- **WHEN** a batch of 1,000 points completes and the host does not relay resource reads
- **THEN** the view draws no point and names `location://jobs/{id}/result` with the job's id

### Requirement: Nearby places from the map

When the host relays tool calls, the view SHALL let the user pick a point on the map and ask for the places near it. It SHALL then call `find_nearby_places` through the host with the point, a radius that reaches the farthest corner of the visible map but no more than 21,000,000 m, and a limit of 50, SHALL draw the answer as the place drawings do, and SHALL offer a way back to the drawing of the call that opened the view. Without relayed tool calls the view SHALL NOT offer the search.

#### Scenario: Search here

- **WHEN** the user picks a point and asks for the places near it
- **THEN** the view calls `find_nearby_places` through the host with the point's latitude and longitude, and draws the places it returns

#### Scenario: Back

- **WHEN** the user goes back after a search
- **THEN** the view shows the drawing of the call that opened it

#### Scenario: Failed search

- **WHEN** the search answers with `isError`
- **THEN** the view shows the result's text and keeps the drawing it showed

#### Scenario: Host without tool calls

- **WHEN** the host does not announce `serverTools`
- **THEN** the map offers no search

### Requirement: Selection in the model's context

When the user selects a drawn feature, the view SHALL tell the model with `ui/update-model-context`, in one text that names the feature: a place by its name, id and coordinates, a point by its coordinates, a measurement by its values. When the host refuses the update, the selection SHALL stay shown and nothing else SHALL change.

#### Scenario: Place selected

- **WHEN** the user selects the marker of a place named "Louvre"
- **THEN** the view sends `ui/update-model-context` with a text that holds "Louvre", the place's id and its coordinates

#### Scenario: Update refused

- **WHEN** the host answers the update with an error
- **THEN** the selection stays shown and the view shows no error

### Requirement: Full screen

When the host offers the `fullscreen` display mode, the view SHALL offer a control that requests it with `ui/request-display-mode`, and in full screen a control that requests `inline`. When the host does not offer it, the view SHALL offer neither.

#### Scenario: Enter full screen

- **WHEN** the host offers `fullscreen` and the user uses the control
- **THEN** the view requests the display mode `fullscreen`

#### Scenario: Back inline

- **WHEN** the view is in full screen and the user uses the control
- **THEN** the view requests the display mode `inline`

#### Scenario: Inline-only host

- **WHEN** the host offers only `inline`
- **THEN** the view shows no full-screen control

### Requirement: Attribution link

When the host announces `openLinks`, "OpenStreetMap" in the attribution SHALL link to `https://www.openstreetmap.org/copyright` and open it with `ui/open-link`; otherwise the attribution SHALL stay plain text.

#### Scenario: Link opened

- **WHEN** the user clicks "OpenStreetMap" in the attribution
- **THEN** the view sends `ui/open-link` with `https://www.openstreetmap.org/copyright`

#### Scenario: Host without links

- **WHEN** the host does not announce `openLinks`
- **THEN** the attribution is plain text
