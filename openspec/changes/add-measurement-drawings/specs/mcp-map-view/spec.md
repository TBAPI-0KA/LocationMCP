## ADDED Requirements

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
