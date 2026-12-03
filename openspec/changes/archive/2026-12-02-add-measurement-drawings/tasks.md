## 1. Geometry

- [x] 1.1 `src/geometry/paths.ts`: densified geodesic paths with unwrapped longitudes; unit tests for the vertices' distances, the segment length, the antimeridian and a path of zero length

## 2. Scenes

- [x] 2.1 `src/scenes/measurements.ts` for `measure_distance`, `find_destination` and `measure_area`, registered in `scenes/index.ts`; unit tests from fixtures, with and without azimuths, and with arguments missing a field

## 3. Server

- [x] 3.1 `opens_map` for the three tools; integration tests of their metadata in the listing; the updated snapshots

## 4. Verify

- [x] 4.1 `scripts/test.sh` passes
- [x] 4.2 In MCPJam Inspector: a distance across the antimeridian, a destination and an area, drawn as specified
- [x] 4.3 `docs/development.md`: the measurement drawings in the map view's section
