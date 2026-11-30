# geodesy Specification

## Purpose
Geodesy on the WGS 84 ellipsoid for the location service, as a library without I/O: conversions between the LLH, ECEF and ENU frames, geodesic and spherical measurements, and polygon areas.

## Requirements

### Requirement: WGS 84 constants

The geodesy package SHALL define the WGS 84 semi-major axis a = 6378137 m and flattening f = 1/298.257223563, and derive from them the semi-minor axis b = a(1 − f), the first eccentricity squared e² = f(2 − f) and the mean radius R1 = (2a + b) / 3.

#### Scenario: Derived values

- **WHEN** the constants are read
- **THEN** b is 6356752.314245 m and R1 is 6371008.771415 m, each within 1e-6 m

### Requirement: LLH to ECEF

The geodesy package SHALL convert geodetic latitude, longitude and ellipsoidal height to Earth-centered, Earth-fixed coordinates in closed form.

#### Scenario: Published example

- **WHEN** the worked example of EPSG Guidance Note 7-2 for method 9602 is converted
- **THEN** x, y and z match the published values within 1 mm

#### Scenario: Equator at the prime meridian

- **WHEN** latitude 0, longitude 0 and height 0 are converted
- **THEN** the result is x = 6378137 m, y = 0 and z = 0, each within 1e-9 m

### Requirement: ECEF to LLH

The geodesy package SHALL convert ECEF coordinates to geodetic latitude, longitude and ellipsoidal height in closed form, with finite results for every input whose components lie within ±1e9 m; points on the polar axis SHALL get longitude 0.

#### Scenario: Published example

- **WHEN** the ECEF values of the EPSG method 9602 example are converted
- **THEN** latitude and longitude match the published values within 0.001″ and the height within 1 mm

#### Scenario: Pole

- **WHEN** the point on the positive z axis 100 m above the ellipsoid is converted
- **THEN** latitude is 90, longitude is 0 and height is 100 m within 1e-6 m

#### Scenario: Earth's center

- **WHEN** x, y and z are all 0
- **THEN** latitude, longitude and height are finite

#### Scenario: Round trip

- **WHEN** random points with latitude strictly between −90 and 90, any longitude and heights from −10 km to 1000 km are converted to ECEF and back
- **THEN** latitude and longitude are reproduced within 1e-9 degrees, longitudes compared modulo 360, and heights within 0.1 mm

### Requirement: ENU from ECEF

The geodesy package SHALL convert ECEF coordinates to east, north and up in the local tangent plane of an LLH origin, and back, with the origin's height taken into account.

#### Scenario: Published example

- **WHEN** the worked example of EPSG Guidance Note 7-2 for method 9836 is converted
- **THEN** east, north and up match the published values within 1 mm

#### Scenario: Origin and zenith

- **WHEN** the origin itself and the point 1000 m above it along the ellipsoid normal are converted
- **THEN** the origin maps to east, north and up 0, and the other point to up 1000 m with east and north 0, each within 1e-6 m

#### Scenario: Round trip

- **WHEN** random ENU points are converted to ECEF and back around random origins
- **THEN** east, north and up are reproduced within 0.1 mm

### Requirement: ENU from LLH

The geodesy package SHALL convert LLH coordinates to ENU around an LLH origin, and back, through ECEF.

#### Scenario: Round trip

- **WHEN** random LLH points with latitude between −89.9 and 89.9 (closer to a pole a degree of longitude is shorter than the frame's rounding) are converted to ENU and back around random origins
- **THEN** latitude and longitude are reproduced within 1e-9 degrees, longitudes compared modulo 360, and heights within 0.1 mm

### Requirement: Inverse geodesic problem

The geodesy package SHALL compute the geodesic distance on the ellipsoid between two points, with the initial azimuth at the first and the final azimuth at the second, clockwise from north in [0, 360); for coincident points the distance SHALL be 0 and no azimuth SHALL be reported.

#### Scenario: Reference geodesics

- **WHEN** the inverse problem is solved for sample lines of Karney's geodesic test set (GeodTest)
- **THEN** distances match within 1 mm and azimuths within 1e-9 degrees

#### Scenario: Coincident points

- **WHEN** both points are equal
- **THEN** the distance is 0 and no azimuth is reported

#### Scenario: Azimuth range

- **WHEN** the inverse problem is solved for random pairs of distinct points
- **THEN** every azimuth lies in [0, 360)

### Requirement: Direct geodesic problem

The geodesy package SHALL compute the destination reached by following the geodesic from an origin along an azimuth for a distance, with the final azimuth at the destination in [0, 360).

#### Scenario: Reference geodesics

- **WHEN** the direct problem is solved for sample lines of GeodTest
- **THEN** the destination's latitude and longitude and the final azimuth match within 1e-9 degrees

#### Scenario: Direct then inverse

- **WHEN** random origins with latitude strictly between −90 and 90, random azimuths and distances from 1 m to 19000 km are solved directly, and the result inversely
- **THEN** the inverse distance matches within 1 mm and the initial azimuth within 1e-6 degrees, compared modulo 360

### Requirement: Geodesic polygon area

The geodesy package SHALL compute the area and perimeter of the polygon whose edges are the geodesics between consecutive vertices, closed from the last vertex to the first; the area SHALL be positive whatever the order of the vertices.

#### Scenario: Octant

- **WHEN** the polygon (0°, 0°), (0°, 90°), (90°, 0°) is measured
- **THEN** the area is one eighth of the WGS 84 ellipsoid's surface within 1 m², and the perimeter is one equatorial quadrant plus two meridian quadrants within 1 mm

#### Scenario: Vertex order

- **WHEN** the vertices of a random polygon are reversed or rotated
- **THEN** area and perimeter stay the same within 1e-9 relative

#### Scenario: Closing vertex repeated

- **WHEN** the first vertex is repeated at the end
- **THEN** area and perimeter equal those of the polygon without the repetition within 1e-9 relative

### Requirement: Haversine on the mean sphere

The geodesy package SHALL compute the great-circle distance on the sphere of mean radius R1 with the haversine formula, with the great-circle initial and final azimuths in [0, 360), and no azimuth for coincident points.

#### Scenario: Quarter great circle

- **WHEN** the distance from (0°, 0°) to (0°, 90°) is computed
- **THEN** it is πR1/2 within 1 mm, and both azimuths are 90 within 1e-9 degrees

#### Scenario: Meridian arc

- **WHEN** the distance from (0°, 0°) to (60°, 0°) is computed
- **THEN** it is πR1/3 within 1 mm, and both azimuths are 0 within 1e-9 degrees

### Requirement: Chord between ECEF points

The geodesy package SHALL compute the straight-line distance between two ECEF points.

#### Scenario: Equatorial chord

- **WHEN** the chord between the ECEF points of (0°, 0°, 0 m) and (0°, 90°, 0 m) is computed
- **THEN** it is a√2 within 1e-6 m

#### Scenario: Height difference

- **WHEN** the chord between the ECEF points of one latitude and longitude at heights 0 m and 250 m is computed
- **THEN** it is 250 m within 1e-6 m

### Requirement: Search bounding box

The geodesy package SHALL compute, for a center and a radius, a latitude range and one or two longitude ranges containing every point within that geodesic distance of the center; the longitudes SHALL cover [−180, 180] when the circle reaches a pole, and split in two ranges when it crosses the antimeridian.

#### Scenario: Containment

- **WHEN** random centers, radii from 1 m to 10000 km and random points within each radius are generated
- **THEN** every point lies inside its box

#### Scenario: Antimeridian

- **WHEN** the center is at longitude 179.9 and the radius reaches past 180°
- **THEN** the box has two longitude ranges, one ending at 180 and one starting at −180

#### Scenario: Pole

- **WHEN** the radius reaches a pole from the center
- **THEN** the longitude range is [−180, 180]
