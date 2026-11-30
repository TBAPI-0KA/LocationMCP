## Context

The first endpoints, built on the geodesy package and the contracts. Paths, conventions and problem types are fixed in the stage design.

## Decisions

### Routes and services

- Route modules `routes/conversions.ts` and `routes/measurements.ts`, registration functions taking `Pick<Cradle, …>` like the health routes, with full paths under `/api/v1`. `createApp` widens its `Pick` accordingly.
- `IConversionService` converts one point between two frames around an optional origin. The conversion route uses it now, and the batch runner of `add-batch-jobs` will, so single and batch conversions share one implementation.
- `IMeasurementService` maps distance, destination and area requests onto the geodesy functions and leaves out the azimuths the package does not report.
- Both are singletons in the container. Their unit tests run against the real geodesy package — pure functions need no mocks — and the route tests mock them.

### Validation errors

The app's `defaultHook` turns a failed parse into the validation problem. Each Zod issue becomes one entry: a JSON Pointer built from the issue path when the body failed, or the first path segment as `parameter` when a query or path parameter did; an unknown-key issue yields one entry per key. A body that is not JSON stays a plain 400 (`about:blank`), raised by Hono's validator and mapped by the error handler. Request bodies are declared required, so a missing or non-JSON content type fails validation instead of skipping it.

### Body limit

Hono's `bodyLimit` middleware, mounted for every route, enforces `[http] max_body_bytes` and answers 413 problem details titled "Content Too Large". It refuses a declared `Content-Length` at once and counts a chunked body while it is read. Bun's own `maxRequestBodySize` answers an empty 413 and closes the connection, so it would pre-empt the problem details; it is set to `Number.MAX_SAFE_INTEGER`, leaving the middleware as the only limit. A probe on Bun 1.4.5 confirmed that this setting lets a 200 MiB body through to the handler.

### Idle timeout

`[http] idle_timeout_ms` becomes `Bun.serve`'s `idleTimeout` in seconds. The schema requires a multiple of 1000 from 1000 to 255000: Bun takes whole seconds and rejects values above 255, as the probe showed. The key keeps the `_ms` convention of the configuration file.

### OpenAPI and reference

- `app.doc31` serves the document at `/api/v1/openapi.json`, with `info.version` set to the service version. Every route is registered with `app.openapi`, so the document cannot miss one.
- Each domain problem is a component schema whose `type` is a constant, referenced by the responses that can carry it; plain errors reference the generic problem schema.
- `@scalar/hono-api-reference` serves `/docs` on the document, with telemetry off and no request proxy, so "try it" requests go straight from the browser to the service.
- The page loads Scalar's browser bundle from jsDelivr, as the integration does by default, but through the `cdn` option pinned to an exact `@scalar/api-reference` version, so the page never picks up a release nobody chose. Serving the bundle from the service would add the 50 MB `@scalar/api-reference` package and a static-asset path through the bundle for one developer page. Only the `/docs` page needs internet access; the API itself does not.

### Configuration

`[http]` gains `max_body_bytes`, 1048576 in every file — room for a batch at its maximum — and `idle_timeout_ms`, 30000. Tests that need a short timeout set it in code. `BASE_CONFIG` in the test support gains both keys.

### Tests

- Unit: the services against the geodesy package; the routes through `app.request()` with mocked services — statuses, shapes, validation errors with their pointers and parameters, 413 for declared and chunked bodies, a body exactly at the limit.
- Integration: the idle timeout on a real listener with a raw socket that sends nothing; the document validated with `@scalar/openapi-parser` and compared with the routes the app registers; `/docs`.

## Dependencies

| Package | Why |
|---|---|
| `@scalar/hono-api-reference` | Serves the Scalar API reference at `/docs` from the OpenAPI document |
| `@scalar/openapi-parser` | Validates the generated document against the OpenAPI 3.1 specification in tests (dev dependency) |

## Risks

- [The reference page needs network access to load its bundle] → the document itself is served locally and is all a client needs; `/docs` is a convenience for developers.
