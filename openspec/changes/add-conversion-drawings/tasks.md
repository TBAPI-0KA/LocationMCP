## 1. Positions and scenes

- [ ] 1.1 `src/geometry/positions.ts`; unit tests against `@location-mcp/geodesy`
- [ ] 1.2 `src/scenes/conversions.ts` for the three tools, registered in `scenes/index.ts`; unit tests for each pair of frames, ENU to ENU without an origin, and batches with and without points

## 2. Large batches

- [ ] 2.1 `ViewHost.readResource` and whether the host relays resource reads; the controller reads the job result of a batch without points; unit tests against mocks for both kinds of host and for a failed read

## 3. Server

- [ ] 3.1 `opens_map` for the three tools; integration tests of their metadata in the listing; the updated snapshots

## 4. Verify

- [ ] 4.1 `scripts/test.sh` passes
- [ ] 4.2 In MCPJam Inspector: a conversion for each pair of frames, `samples/capitals.csv`, and `samples/grid-1000.csv` with its points read through the host
- [ ] 4.3 `docs/development.md`: the conversion drawings and large batches in the map view's section
