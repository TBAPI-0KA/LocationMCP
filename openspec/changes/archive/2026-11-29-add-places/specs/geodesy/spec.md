## ADDED Requirements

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
