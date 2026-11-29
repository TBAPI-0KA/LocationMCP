## Why

The geodesy package and the contracts become an API: the stateless endpoints that stage 3 turns into MCP tools, with the OpenAPI document that describes them, and the request limits and validation answers that stage 1's review asked for before any endpoint takes input.

## What Changes

- `POST /api/v1/conversions`: one point between `llh`, `ecef` and `enu`, answered immediately; `origin` required whenever either frame is `enu`.
- `POST /api/v1/geodesy/distance` (`geodesic` by default, `haversine` or `chord`, with azimuths where defined), `POST /api/v1/geodesy/destination` and `POST /api/v1/geodesy/area`.
- The OpenAPI 3.1 document at `/api/v1/openapi.json` and the Scalar reference at `/docs`.
- Validation failures as 400 problem details listing every invalid field.
- A maximum body size answered with 413 problem details, and an idle timeout, both from configuration: `[http] max_body_bytes` and `idle_timeout_ms` in every service file.

## Impact

- New capabilities: `coordinate-conversion`, `geodesic-measurements`, `api-documentation`. `service-runtime` gains the body limit, the idle timeout and validation errors.
- New dependencies: `@scalar/hono-api-reference`, and `@scalar/openapi-parser` for tests.
- Configuration files without the two new keys no longer load.
