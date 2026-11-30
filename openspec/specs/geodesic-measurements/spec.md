# geodesic-measurements Specification

## Purpose
Geodesic measurements over REST on the WGS 84 ellipsoid: the distance and azimuths between two points by several methods, the destination of a geodesic, and the area and perimeter of a polygon.

## Requirements

### Requirement: Distance

`POST /api/v1/geodesy/distance` SHALL answer 200 with the distance in meters from LLH point `from` to LLH point `to` by `method`: `geodesic`, the default, on the ellipsoid; `haversine` on the mean sphere; both ignoring heights; or `chord`, the straight line between the ECEF points, heights included. The response SHALL name the method used.

#### Scenario: Default method

- **WHEN** a client requests the distance of a line from Karney's geodesic test set (GeodTest) without `method`
- **THEN** the response names `geodesic` and the distance matches the reference within 1 mm

#### Scenario: Haversine

- **WHEN** a client requests the `haversine` distance from (0°, 0°) to (0°, 90°)
- **THEN** the distance is a quarter of the mean sphere's circumference, πR1/2, within 1 mm

#### Scenario: Chord with heights

- **WHEN** a client requests the `chord` between one latitude and longitude at heights 0 m and 250 m
- **THEN** the distance is 250 m within 1e-6 m

#### Scenario: Unknown method

- **WHEN** `method` is `vincenty`
- **THEN** the response is 400 with an error at `#/method`

### Requirement: Distance azimuths

A distance result SHALL carry `initialAzimuth` and `finalAzimuth` in [0, 360) for the `geodesic` method, on the ellipsoid, and the `haversine` method, along the great circle; it SHALL carry none for `chord` or for coincident points.

#### Scenario: Geodesic azimuths

- **WHEN** a client requests the geodesic distance of a GeodTest line
- **THEN** both azimuths match the reference within 1e-9 degrees

#### Scenario: Chord

- **WHEN** a client requests a `chord` distance
- **THEN** the response has neither `initialAzimuth` nor `finalAzimuth`

#### Scenario: Coincident points

- **WHEN** `from` and `to` are the same point
- **THEN** the distance is 0 and the response has no azimuth

### Requirement: Destination

`POST /api/v1/geodesy/destination` SHALL answer 200 with the `point` reached by following the geodesic from `origin` along `azimuth`, in [0, 360), for `distance` meters, in [0, 1e9], keeping the origin's height, together with the `finalAzimuth` there in [0, 360).

#### Scenario: Reference destination

- **WHEN** a client requests the destination of a GeodTest line
- **THEN** the point's latitude and longitude and the final azimuth match the reference within 1e-9 degrees

#### Scenario: Zero distance

- **WHEN** `distance` is 0
- **THEN** the point equals the origin within 1e-9 degrees and the final azimuth equals the azimuth

#### Scenario: Height kept

- **WHEN** the origin has height 120 m
- **THEN** the destination has height 120 m

#### Scenario: Out of range

- **WHEN** `azimuth` is 360, or `distance` is 1.5e9
- **THEN** the response is 400 with an error at `#/azimuth`, or at `#/distance`

### Requirement: Polygon area

`POST /api/v1/geodesy/area` SHALL answer 200 with the `area` in square meters and the `perimeter` in meters of the geodesic polygon through `vertices`, at least 3 LLH points, closed from the last vertex back to the first, whatever their order.

#### Scenario: Octant

- **WHEN** a client requests the area of (0°, 0°), (0°, 90°), (90°, 0°)
- **THEN** the area is one eighth of the WGS 84 ellipsoid's surface within 1 m²

#### Scenario: Reversed vertices

- **WHEN** a client sends the same vertices in reverse order
- **THEN** area and perimeter are the same within 1e-9 relative

#### Scenario: Too few vertices

- **WHEN** `vertices` holds two points
- **THEN** the response is 400 with an error at `#/vertices`
