# mcp-tools Specification

## Purpose
The tools through which an MCP client converts coordinates, measures geodesics and manages saved places: their names, schemas, annotations, results and failure texts, identical for clients of both protocol eras.

## Requirements

### Requirement: Tool catalog

The server SHALL list nine tools — `convert_coordinates`, `measure_distance`, `find_destination`, `measure_area`, `list_places`, `find_nearby_places`, `create_place`, `update_place` and `delete_place` — each with a title and a description.

#### Scenario: Listing

- **WHEN** a client lists the tools
- **THEN** the result holds exactly those nine names, each with a title and a description

### Requirement: Tool annotations

Every tool SHALL be annotated closed-world. The six reading tools SHALL be annotated read-only and idempotent; `create_place` SHALL be annotated as neither destructive nor idempotent; `update_place` and `delete_place` SHALL be annotated destructive and idempotent.

#### Scenario: Read tools

- **WHEN** a client reads the annotations of `list_places`
- **THEN** `readOnlyHint` is true, `idempotentHint` is true and `openWorldHint` is false

#### Scenario: Write tools

- **WHEN** a client reads the annotations of `create_place` and `delete_place`
- **THEN** `create_place` has `destructiveHint` false and `idempotentHint` false
- **AND** `delete_place` has `destructiveHint` true and `idempotentHint` true

### Requirement: Descriptions for models

Each tool description SHALL state what its arguments mean, including the datum WGS 84, angles in degrees, lengths and heights in meters, and azimuths clockwise from true north in [0, 360).

#### Scenario: Units in the description

- **WHEN** a client reads the description of `find_destination`
- **THEN** it states that the azimuth is in degrees clockwise from true north and the distance is in meters

### Requirement: Input schemas

Each tool SHALL declare an input schema that is a JSON Schema 2020-12 object with `additionalProperties` false and with no `anyOf`, `oneOf` or `allOf` at its root. An LLH `height` SHALL be optional and default to 0.

#### Scenario: Strict root

- **WHEN** a client reads the input schema of any tool
- **THEN** its type is `object`, `additionalProperties` is false, and it has no `anyOf`, `oneOf` or `allOf` member at the root

#### Scenario: Point alternatives

- **WHEN** a client reads the input schema of `convert_coordinates`
- **THEN** the `point` property is an `anyOf` of the LLH, ECEF and ENU shapes

#### Scenario: Default height

- **WHEN** `measure_distance` is called with LLH points that have no `height`
- **THEN** the call succeeds and the heights are taken as 0

### Requirement: Structured results

Each tool SHALL declare an output schema and answer success with `structuredContent` that conforms to it, together with the same JSON as text content.

#### Scenario: Structured and text

- **WHEN** `measure_area` succeeds
- **THEN** the result has `structuredContent` with `area` and `perimeter`
- **AND** its text content is the same JSON

### Requirement: Convert coordinates

`convert_coordinates` SHALL convert `point` from the frame `from` to the frame `to`, each of `llh`, `ecef` and `enu`, and return the converted point. The members of `point` SHALL be those of the `from` frame: `latitude`, `longitude` and `height` for LLH, `x`, `y` and `z` for ECEF, `east`, `north` and `up` for ENU. A `point` that does not match `from` SHALL be answered with an `isError` result naming the expected members, without calling the service.

#### Scenario: LLH to ECEF

- **WHEN** a client converts the LLH point at latitude 0, longitude 0 and height 0 to ECEF
- **THEN** the point is x 6378137, y 0, z 0 within a millimeter

#### Scenario: Point does not match the frame

- **WHEN** a client converts from `ecef` with a point that has `latitude` and `longitude`
- **THEN** the result has `isError` true and its text names the expected members `x`, `y` and `z`

### Requirement: ENU origin

`convert_coordinates` SHALL require `origin`, an LLH point, when `from` or `to` is `enu`. A call without it SHALL ask the client for the origin as the `mcp-elicitation` requirements describe, and continue with the answer. It SHALL answer with an `isError` result naming `origin`, without calling the service, when the client does not support elicitation or the user declines, cancels or answers with an invalid point.

#### Scenario: ENU target without an origin

- **WHEN** a client without elicitation converts an LLH point to `enu` without `origin`
- **THEN** the result has `isError` true and its text names `origin`
- **AND** the service receives no request

#### Scenario: ENU source without an origin

- **WHEN** a client without elicitation converts an ENU point to `llh` without `origin`
- **THEN** the result has `isError` true and its text names `origin`

#### Scenario: Origin missing, user answers

- **WHEN** a client that supports elicitation converts from `llh` to `enu` without `origin`, and the user supplies an origin
- **THEN** the result is the conversion relative to that origin

#### Scenario: Origin missing, user declines

- **WHEN** the user declines or cancels the question for the origin
- **THEN** the result has `isError` true and its text names `origin`, and the service has not been called

#### Scenario: ENU with an origin

- **WHEN** a client converts the ENU point 0, 0, 0 to LLH with an origin
- **THEN** the client is not asked, and the result is the origin

### Requirement: Measure distance

`measure_distance` SHALL return the distance in meters between two LLH points by the method `geodesic` (the default), `haversine` or `chord`, and the initial and final azimuths when the service reports them.

#### Scenario: Default method

- **WHEN** a client measures between two points without `method`
- **THEN** the result's `method` is `geodesic` and `distance` is the ellipsoidal geodesic length in meters

#### Scenario: Unknown method

- **WHEN** a client passes the method `manhattan`
- **THEN** the result has `isError` and names `method`, and the service is not called

### Requirement: Find destination

`find_destination` SHALL return the LLH point reached from `origin` by traveling `distance` meters along the geodesic that starts at `azimuth`, and the final azimuth.

#### Scenario: Due north

- **WHEN** a client travels 111,319 m at azimuth 0 from latitude 0, longitude 0
- **THEN** the result's latitude is near 1 and its longitude is 0
- **AND** `finalAzimuth` is in [0, 360)

### Requirement: Measure area

`measure_area` SHALL return the area in square meters and the perimeter in meters of the polygon through `vertices`, at least three LLH points.

#### Scenario: Square

- **WHEN** a client measures four vertices of a square of about one degree
- **THEN** the result has a positive `area` and a `perimeter` of about four degrees of arc

#### Scenario: Too few vertices

- **WHEN** a client passes two vertices
- **THEN** the result has `isError` true and a line naming `vertices`

### Requirement: List places

`list_places` SHALL return a page of saved places, at most `limit` (1 to 100, default 50), and a `nextCursor` when more follow. A `cursor` taken from a previous result SHALL continue after that page. The server SHALL pass cursors through without interpreting them.

#### Scenario: Second page

- **WHEN** a client lists with a `cursor` that a previous result carried as `nextCursor`
- **THEN** the result holds the places after that page

#### Scenario: Last page

- **WHEN** a client lists the final page
- **THEN** the result has no `nextCursor`

#### Scenario: Limit out of range

- **WHEN** a client lists with `limit` 0
- **THEN** the result has `isError` true and a line naming `limit`

### Requirement: Find nearby places

`find_nearby_places` SHALL return the saved places within `radius` meters (more than 0, up to 21,000,000) of the point given by `latitude` and `longitude`, nearest first, at most `limit`, each with its distance in meters.

#### Scenario: Nearest first

- **WHEN** places lie 1 km and 2 km from the point and the radius is 5 km
- **THEN** the items come in that order, each with its `distance`

#### Scenario: Invalid radius

- **WHEN** a client passes a radius of 0
- **THEN** the result has `isError` true and a line naming `radius`

### Requirement: Create a place

`create_place` SHALL create a place from `name`, `latitude` and `longitude` and the optional `height`, `description` and `tags`, and return it.

#### Scenario: Created

- **WHEN** a client creates a place named "Eiffel Tower"
- **THEN** the result is the place with an `id`, `height` 0 and no description

#### Scenario: Name taken

- **WHEN** a client creates a place whose name is already in use
- **THEN** the result has `isError` true and its text names the name

### Requirement: Update a place

`update_place` SHALL change the members it is given of the place with the given `id` and return the updated place. A `description` of null SHALL remove the description, and an absent `description` SHALL leave it unchanged.

#### Scenario: Remove the description

- **WHEN** a client updates a place with `description` null
- **THEN** the returned place has no description

#### Scenario: Leave the description

- **WHEN** a client updates only the `name`
- **THEN** the returned place keeps its description

#### Scenario: Unknown place

- **WHEN** a client updates an `id` that does not exist
- **THEN** the result has `isError` true and its text names the id

#### Scenario: Rename to a taken name

- **WHEN** a client renames a place to the name of another
- **THEN** the result has `isError` true and its text names the name

### Requirement: Delete a place

`delete_place` SHALL first ask the client to confirm, as the `mcp-elicitation` requirements describe, and answer an object with `deleted` and `place`. On confirmation it SHALL delete the place and answer `deleted` true with the place as it was; otherwise it SHALL delete nothing and answer, without an error, `deleted` false with the place as it is. A client without elicitation SHALL be treated as confirming, without a question. An unknown `id` SHALL get an `isError` result naming it.

#### Scenario: Deleted

- **WHEN** the user confirms the deletion of an existing place
- **THEN** the result has `deleted` true and the place as it was, and the place can no longer be listed

#### Scenario: Not confirmed

- **WHEN** the user declines, cancels or answers `confirm` false
- **THEN** the result is not an error, `deleted` is false, and the place still exists

#### Scenario: Unknown id

- **WHEN** a client deletes an `id` that does not exist
- **THEN** the result has `isError` true and its text names the id

#### Scenario: Client without elicitation

- **WHEN** a client without elicitation deletes an existing place
- **THEN** the place is deleted without a question, and the result has `deleted` true and the place as it was

### Requirement: Validation failures as tool results

When the service rejects a call as invalid, the tool SHALL answer with an `isError` result holding one line per invalid argument, `<path>: <detail>`, where the path is the argument's path in the tool's input: the service's JSON Pointer `/point/latitude` becomes `point.latitude`, and array positions are written `vertices[0].latitude`.

#### Scenario: Latitude out of range

- **WHEN** a client converts a point with latitude 91
- **THEN** the result has `isError` true and a line that starts with `point.latitude`

#### Scenario: Several invalid arguments

- **WHEN** a client creates a place with an empty name and longitude 200
- **THEN** the result has a line for `name` and a line for `longitude`

### Requirement: Service failures as tool results

When the location service is unreachable or does not answer in time, a tool SHALL answer with an `isError` result holding one fixed sentence. Failure texts SHALL contain no URL, no status line and no response body.

#### Scenario: Service down

- **WHEN** a client calls any tool while the service is unreachable
- **THEN** the result has `isError` true and the same fixed sentence for every tool
- **AND** the text names no address

#### Scenario: Unexpected reply

- **WHEN** the service answers with an error that is neither validation, 404 nor name taken
- **THEN** the result has `isError` true and a fixed sentence without the status or the body

### Requirement: Argument errors

The server SHALL answer arguments that do not match a tool's input schema — a missing required member, an unknown member, a value of the wrong type, an unknown enum value — with an `isError` result naming the member, without calling the service, so a model can correct its call; and SHALL answer an unknown tool name with a protocol error (`-32602`).

#### Scenario: Unknown tool

- **WHEN** a client calls a tool named `teleport`
- **THEN** the response is a protocol error `-32602`

#### Scenario: Wrong type

- **WHEN** a client calls `find_destination` with `azimuth` as a string
- **THEN** the result has `isError` and names `azimuth`, and the service is not called

#### Scenario: Unknown member

- **WHEN** a client calls `delete_place` with an extra member
- **THEN** the result has `isError` and names that member

### Requirement: Same results in both eras

Every tool SHALL return the same content and structured content to clients of 2026-07-28 and of earlier revisions. Results to 2026-07-28 clients SHALL carry `resultType`; results to earlier revisions SHALL NOT.

#### Scenario: Modern result

- **WHEN** a 2026-07-28 client calls `measure_distance`
- **THEN** the result has `resultType` `complete` and the structured content

#### Scenario: Legacy result

- **WHEN** a client that initialized with 2025-11-25 makes the same call
- **THEN** the structured content equals the modern one and the result has no `resultType`

### Requirement: Tool list caching

For 2026-07-28 clients, the result of `tools/list` SHALL carry `ttlMs` 300000 and `cacheScope` `public`.

#### Scenario: Cache hints

- **WHEN** a 2026-07-28 client lists the tools
- **THEN** the result carries `ttlMs` 300000 and `cacheScope` `public`

### Requirement: Server instructions

The server instructions SHALL state the conventions — WGS 84, degrees, meters, azimuths clockwise from true north, the origin that ENU needs — and when to use which tool, SHALL be shorter than 4,096 characters, and SHALL be identical for clients of both eras.

#### Scenario: Length

- **WHEN** a client reads the instructions
- **THEN** they are shorter than 4,096 characters and mention each of the nine tools

#### Scenario: Both eras

- **WHEN** a 2026-07-28 client and a 2025-11-25 client read the instructions
- **THEN** the texts are equal
