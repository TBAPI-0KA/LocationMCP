## Why

Stage 2 of the roadmap: the location service behind the MCP server. When it is done, the service converts coordinates, measures geodesics, keeps places, runs batch conversions as jobs with progress, and reports changes on one event stream — everything stage 3 maps onto MCP tools, resources, tasks and notifications.

## What Changes

Six commits, each carrying its own change:

- `add-geodesy-package` — `service/packages/geodesy`: WGS 84 conversions between LLH, ECEF and ENU, the inverse and direct geodesic problems, polygon areas, haversine and chord distances.
- `add-api-contracts` — `service/packages/contracts`: DTO interfaces and Zod schemas with OpenAPI metadata for every request, response and problem of the stage.
- `add-measurement-endpoints` — single conversions, distance, destination and area; the OpenAPI document and the Scalar reference; body-size limit, idle timeout and validation problems.
- `add-places` — saved places with cursor pagination and nearby search; TypeORM entities, and migrations run at startup.
- `add-batch-jobs` — batch conversions as persisted jobs with progress, results and cancellation, run in process under a concurrency limit.
- `add-event-stream` — server-sent events for place and job changes, with `Last-Event-ID` resumption and `reset`.

## Impact

- New capabilities: `geodesy`, `coordinate-conversion`, `geodesic-measurements`, `api-documentation`, `places`, `batch-jobs`, `service-events`. `service-runtime` gains request limits, validation problems and migrations at startup.
- New configuration keys in every service file: `[http] max_body_bytes` and `idle_timeout_ms`, and the `[jobs]` section.
- The service needs its database at startup from `add-places` on.
- Out of scope: the MCP surface (stage 3) and the map view (stage 4).
