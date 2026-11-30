## Context

Stage 2 fills the service that stage 1 left with health endpoints only. Its main consumer is stage 3's Rust MCP server: it maps places to `location://places/{id}` resources with MCP pagination, maps jobs to progress notifications and Tasks, cancels jobs when its clients cancel, and follows one event stream for everything. Decisions that belong to one change live in its design; this file holds the ones that cut across.

## Decisions

### Commit order

The geodesy package first: everything computes with it. The contracts next, so the endpoints are built against a fixed surface. Then the stateless endpoints with the request limits and the OpenAPI document; places with the first persistence; jobs on top of the conversion service and the database; and the event stream last, because it publishes what places and jobs do.

### Workspace packages

`service/packages/geodesy` and `service/packages/contracts`, named `@location-mcp/geodesy` and `@location-mcp/contracts`, private, consumed as TypeScript sources through `workspace:*`. Bun bundles them into the image like the app's own code, so the Dockerfile does not change. Each package has its tests in `test/unit` (and `test/integration` where needed), mirroring its `src/`.

### API conventions

- Base path `/api/v1`; JSON members in camelCase; timestamps in ISO 8601 UTC with milliseconds; units per the project spec: WGS 84, degrees, meters, azimuths clockwise from true north in [0, 360).
- Coordinates: LLH `latitude`, `longitude`, `height`; ECEF `x`, `y`, `z`; ENU `east`, `north`, `up`. LLH inputs may omit `height`, which then is 0.
- Responses leave optional members out rather than sending `null`; `null` appears only in a place patch, to remove the description.
- Request objects are strict: an unknown member is a validation error.
- Collections answer `{ items, nextCursor }`, with `nextCursor` absent on the last page, as in MCP's own pagination.

### Problem types

Plain HTTP errors keep `about:blank`: 404, 413, 500, 503 and a body that is not JSON. Domain errors use path-absolute URI references under the API base, which RFC 9457 allows; they identify the problem, are documented in the OpenAPI document, and are not served as pages:

| Type | Status | Extension members |
|---|---|---|
| `/api/v1/problems/validation-error` | 400 | `errors`: each a `detail` with a `pointer` (JSON Pointer into the body) or a `parameter` (path or query parameter name) |
| `/api/v1/problems/place-name-taken` | 409 | — |
| `/api/v1/problems/job-not-completed` | 409 | `jobStatus` |
| `/api/v1/problems/job-finished` | 409 | `jobStatus` |

### Designed for the MCP server

- Ids are UUIDv7 and stable: a place keeps its id for life, so `location://places/{id}` stays valid.
- Cursors are opaque and survive deletions between pages, so the MCP server can pass them on as MCP cursors.
- Events carry the complete resource, place or job, as REST represents it. The only follow-up request is a job's result, fetched once the job completes, because a result can hold thousands of points.
- Cancelling answers with the cancelled job, and the job conflicts carry `jobStatus`, so a client's cancel maps to one request whatever state the job is in.
- One stream, with integer ids that keep increasing across restarts, `Last-Event-ID` resumption and `reset` as the signal to resynchronize over REST.

### Coordinate magnitudes

Beyond the ranges for latitude and longitude, heights and ECEF and ENU components are bounded to ±1e9 m, about two and a half times the distance to the Moon. Squares of larger values overflow inside the ECEF to LLH conversion, and a non-finite result would reach the client as JSON `null`.

### Configuration

Every service file — local, test, docker — gains the same keys: `[http] max_body_bytes` and `idle_timeout_ms`; `[jobs] max_points`, `concurrency`, `point_delay_ms` and `progress_interval_ms`. Each change adds the keys it uses. Everything else is a constant: page limits, the event buffer size, the heartbeat interval (half the idle timeout).

### Layering and tests

As in stage 1: route modules are registration functions taking `Pick<Cradle, …>`; services and repositories sit behind interfaces registered in the Awilix container; repositories use TypeORM with `EntitySchema` and bound parameters. Unit tests run against mocked interfaces; integration tests run against `location_test`, with the migrations applied and the tables emptied between tests.

### Specs in this stage

The changes only add requirements. `service-runtime` grows in `add-measurement-endpoints` and `add-places`, `geodesy` in `add-places`. `add-api-contracts` has no spec delta (`skip_specs: true`): what the contracts do is observable only through the endpoints, whose specs carry the rules; its design gives the reasons.
