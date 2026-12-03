## ADDED Requirements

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
