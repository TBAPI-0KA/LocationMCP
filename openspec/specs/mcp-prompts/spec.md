# mcp-prompts Specification

## Purpose
Prompts that start common location tasks from a host's prompt or slash-command menu, and the completion of their arguments. Prompt arguments are single tokens, so places are given by id.

## Requirements

### Requirement: Prompt listing

The server SHALL declare the `prompts` capability without `listChanged` and list the prompts `convert-file`, `explore-place` and `compare-places` with their arguments, and for 2026-07-28 clients SHALL mark the list with `ttlMs` 300000 and scope `public`.

#### Scenario: Three prompts

- **WHEN** a client calls `prompts/list`
- **THEN** the result holds the three prompts, `convert-file` with the required arguments `path` and `to`, `explore-place` with the required `place` and the optional `radius`, and `compare-places` with the required `from` and `to`

### Requirement: Convert-file prompt

`convert-file` SHALL return one user message that asks the model to convert the file named by `path` into the frame `to` (`llh`, `ecef` or `enu`) with the `convert_file` tool, and to summarize the result with the point count, the extent and a few converted points.

#### Scenario: Message

- **WHEN** a client gets `convert-file` with `path` `samples/capitals.csv` and `to` `ecef`
- **THEN** the result holds a user message that names `convert_file`, the path and the frame

### Requirement: Explore-place prompt

`explore-place` SHALL embed the place with the id `place` as a resource `location://places/{id}` and ask the model to find nearby places with `find_nearby_places` within `radius` meters, 10000 when omitted, and to describe them with their distances and bearings, using `measure_distance` for the azimuths.

#### Scenario: Default radius

- **WHEN** a client gets `explore-place` with an existing place id and no `radius`
- **THEN** the messages embed that place as a resource and the request names the radius 10000

#### Scenario: Given radius

- **WHEN** a client gets `explore-place` with `radius` 5000
- **THEN** the request names the radius 5000

### Requirement: Compare-places prompt

`compare-places` SHALL embed the places `from` and `to` as resources and ask the model to measure the distance between them with all three methods of `measure_distance` and to explain the differences.

#### Scenario: Two places

- **WHEN** a client gets `compare-places` with two existing place ids
- **THEN** the messages embed both places as resources and the request names the three methods of `measure_distance`

### Requirement: Prompt argument errors

The server SHALL answer `prompts/get` with a `-32602` error naming the argument when a required argument is missing, a place id is unknown, `to` of `convert-file` is not a frame, or `radius` is not a number greater than 0 and at most 21,000,000; and with a `-32603` error and a fixed message that carries no URL or internals when the service is unreachable.

#### Scenario: Unknown place

- **WHEN** a client gets `explore-place` with the id of a place that does not exist
- **THEN** the server answers `-32602` and the message names the argument `place`

#### Scenario: Invalid frame

- **WHEN** a client gets `convert-file` with `to` `utm`
- **THEN** the server answers `-32602` and the message names the argument `to`

#### Scenario: Invalid radius

- **WHEN** a client gets `explore-place` with `radius` `far`
- **THEN** the server answers `-32602` and the message names the argument `radius`

#### Scenario: Service down

- **WHEN** a client gets `compare-places` while the service is unreachable
- **THEN** the server answers `-32603` and the message names neither a host nor a port

### Requirement: Same prompts in both eras

The server SHALL return the same messages for a prompt to clients of 2026-07-28 and of earlier revisions.

#### Scenario: Both eras

- **WHEN** a 2026-07-28 client and a 2025-11-25 client get `compare-places` with the same arguments
- **THEN** both receive the same messages

### Requirement: Prompt argument completion

The server SHALL answer `completion/complete` for prompt arguments, filtering every value by the typed prefix: the frames for `to` of `convert-file`; 1000, 5000, 10000 and 50000 for `radius` of `explore-place`; and place ids, matched as for the place resource template, for `place` of `explore-place` and `from` and `to` of `compare-places`.

#### Scenario: Frames

- **WHEN** a client completes `to` of `convert-file` with the value "e"
- **THEN** the values are `ecef` and `enu`

#### Scenario: Radius

- **WHEN** a client completes `radius` of `explore-place` with the value "5"
- **THEN** the values are `5000` and `50000`

#### Scenario: Place ids

- **WHEN** a client completes `from` of `compare-places` with the value "lou" and a place named "Louvre" exists
- **THEN** the values include that place's id

### Requirement: Path completion

The server SHALL complete `path` of `convert-file` with the files that have the extension `.csv`, `.geojson` or `.json` under the allowlisted directories, at most 3 directory levels deep, filtered by the typed prefix, sorted and limited to 100. Each value SHALL be in the form `convert_file` accepts: relative to the server's working directory when the file lies under it, absolute otherwise.

#### Scenario: Files

- **WHEN** a client completes `path` of `convert-file` with the value "samples/" and `samples/capitals.csv` lies in an allowlisted directory
- **THEN** the values include `samples/capitals.csv`

#### Scenario: Other files left out

- **WHEN** a client completes `path` and an allowlisted directory holds `notes.txt`
- **THEN** the values do not include it

#### Scenario: Outside the allowlist

- **WHEN** a client completes `path` and a coordinate file lies outside every allowlisted directory
- **THEN** the values do not include it
