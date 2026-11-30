## Why

The endpoints of this stage need one definition of every request and response that serves validation, the OpenAPI document and the TypeScript types alike. Writing the contracts before the endpoints fixes the API surface in one reviewable place, typed against explicit DTO interfaces as the lint rules require.

## What Changes

- `service/packages/contracts` (`@location-mcp/contracts`): an explicit DTO interface and a Zod 4 schema with OpenAPI metadata for every request and response of the stage — coordinates and frames, single and batch conversions, distance, destination and area, places with their list and nearby queries, jobs and their results, event payloads, and problem details with the validation, conflict and job problem types.
- `ProblemDetails` moves from the service into the package; the service's problem helpers and health routes use it.
- Unit tests for the schemas: the ranges, defaults, strictness and cross-field rules that the endpoint specs require.

## Impact

- No observable behavior yet: the schemas take effect with the endpoints, whose specs carry the rules, so this change has no spec delta (`skip_specs: true`).
- No new dependency: `zod` and `@hono/zod-openapi` are in the workspace catalog already.
