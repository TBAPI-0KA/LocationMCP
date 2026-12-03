## 1. Positions and scenes

- [x] 1.1 `src/geometry/positions.ts`; unit tests against `@location-mcp/geodesy`
- [x] 1.2 `src/scenes/conversions.ts` for the three tools, registered in `scenes/index.ts`; unit tests for each pair of frames, ENU to ENU without an origin, and batches with and without points

## 2. Large batches

- [x] 2.1 `ViewHost.readResource` and whether the host relays resource reads; the controller reads the job result of a batch without points; unit tests against mocks for both kinds of host and for a failed read

## 3. Server

- [x] 3.1 `opens_map` for the three tools; integration tests of their metadata in the listing; the updated snapshots

## 4. Verify

- [x] 4.1 `scripts/test.sh` passes
- [x] 4.2 In MCPJam Inspector: LLH to ECEF, ECEF to ENU with its origin, `samples/capitals.csv`, and `convert_points` with 120 points read through the host, since MCPJam ends a call after 10 seconds and `samples/grid-1000.csv` takes about 20 in the stack
- [x] 4.3 `docs/development.md`: the conversion drawings and large batches in the map view's section
