## Context

The contracts are what the endpoint specs describe as inputs, outputs and errors, written down as code before the endpoints exist. The rules themselves are specified in `coordinate-conversion`, `geodesic-measurements`, `places`, `batch-jobs`, `service-events` and `service-runtime`; the stage design fixes the conventions and the problem types.

## Decisions

### No capability of its own

The package's only observable behavior is the API's: what a request must look like and what comes back. An `api-contracts` spec would either repeat the endpoint requirements or hold statements about code — schemas typed against interfaces, OpenAPI metadata attached — that no client can observe. So the requirements live with the endpoints, `api-documentation` covers the document generated from the schemas, and this change carries `skip_specs: true`.

### Layout

`@location-mcp/contracts`, private, with its sources exported directly like the geodesy package. One module per resource — `coordinates`, `conversions`, `measurements`, `places`, `jobs`, `events`, `problems` — re-exported by `index.ts`. It depends on `zod` and `@hono/zod-openapi` only, not on the geodesy package: DTOs and domain types have the same shape, so services pass values across without copying.

### DTOs and schemas

- Every DTO is an explicit interface, and every schema is annotated with it as `z.ZodType<Dto>`, so the `typedef` rule holds and the compiler checks the schema against the interface.
- Optional members are declared `?: T | undefined`, which is what `.optional()` yields under `exactOptionalPropertyTypes`, as `ProblemDetails` does today.
- The annotation hides `.extend()` and `.partial()`, so schemas with common members share field-level schemas — latitude, longitude, name — instead of deriving one object from another.
- Reusable schemas carry OpenAPI component names (`.openapi("Place")`), so the document references them instead of inlining them; each domain problem is its own component whose `type` is a constant.

### Validation mechanics

- Request objects are strict, so a misspelt `heigth` fails instead of silently defaulting the height to 0.
- Zod 4 rejects infinite numbers, including the `1e999` that `JSON.parse` turns into infinity; the ranges and limits are those the endpoint specs state.
- Conversion requests are a union discriminated by `from`, which fixes the shape of the point; a refinement requires `origin` when either frame is `enu` and reports it at `origin`.
- The batch request schema comes from a factory that takes the configured maximum of points, so the OpenAPI document states the real limit, and an oversized batch fails like any other field.
- A place patch is strict and needs at least one member; its `description` accepts `null`.

### Problem details

`ProblemDetails` gains the extension members of the domain types: `errors` for validation — each a `detail` with a `pointer` (a JSON Pointer into the body, as a URI fragment) or a `parameter` (a path or query parameter name), the shape of RFC 9457's own example — and `jobStatus` for the job conflicts. The type URIs and titles are constants of the package.

### Events

`events` names the event types and maps each to its payload DTO — `Place` for place events, `Job` for job events, an empty object for `reset` — so the stream and its OpenAPI description share one definition.

## Risks

- [Annotated schemas lose their concrete Zod types] → routes take them as `ZodType`, which `createRoute` accepts; composition happens at field level.
