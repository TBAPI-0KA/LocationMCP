## 1. Package

- [x] 1.1 `service/packages/contracts` with `package.json`, `tsconfig.json` and `src/index.ts`; the service depends on it through `workspace:*`; verify `scripts/test.sh --static` passes

## 2. Schemas

- [x] 2.1 Coordinates and frames: LLH with `height` default 0, ECEF, ENU, the ±1e9 m bound; unit tests on ranges and boundaries, `1e999`, unknown members
- [x] 2.2 Conversions: the single request discriminated by `from` with the `origin` rule, the batch request factory with its maximum, the results; unit tests for each rule
- [x] 2.3 Measurements: distance with the method default, destination, area with at least 3 vertices; unit tests on defaults and bounds
- [x] 2.4 Places: place, create, patch, list and nearby queries, cursor; unit tests on trimming, limits and the patch rules
- [x] 2.5 Jobs, job results and event payloads; unit tests that they parse the representations the endpoints will send
- [x] 2.6 Problem details with `errors` and `jobStatus` and the type constants; `problem.ts` and the health routes use them; verify the service's existing tests pass unchanged

## 3. Verification

- [x] 3.1 `scripts/test.sh --static --unit` passes
