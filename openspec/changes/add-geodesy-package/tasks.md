## 1. Package

- [ ] 1.1 `service/packages/geodesy` with `package.json`, `tsconfig.json` and `src/index.ts`; `geographiclib-geodesic` and `fast-check` in the workspace catalog; verify `bun install --frozen-lockfile` and `scripts/test.sh --static` pass
- [ ] 1.2 Workspace scripts `check:types`, `test:unit` and `test:integration` cover every member; verify `scripts/test.sh --unit` runs the package's tests
- [ ] 1.3 `docs/development.md`: the package in the repository layout, and where its tests live

## 2. Conversions

- [ ] 2.1 `WGS84` constants; unit test of the derived values
- [ ] 2.2 `llhToEcef` and `ecefToLlh`, the latter ported from GeographicLib with attribution; unit tests on the EPSG 9602 example, the pole, the center; round-trip and finiteness properties
- [ ] 2.3 `ecefToEnu`, `enuToEcef`, `llhToEnu`, `enuToLlh`; unit tests on the EPSG 9836 example, the origin and a point straight above it; round-trip properties

## 3. Measurements

- [ ] 3.1 `geodesicInverse` and `geodesicDirect`, azimuths in [0, 360) and none for coincident points; GeodTest lines as references; direct-then-inverse and azimuth-range properties
- [ ] 3.2 `geodesicPolygon`; the octant triangle as reference; rotation, reversal and repeated-vertex properties
- [ ] 3.3 `sphericalInverse` and `chordDistance`; analytic references

## 4. Verification

- [ ] 4.1 `scripts/test.sh --static --unit` passes
