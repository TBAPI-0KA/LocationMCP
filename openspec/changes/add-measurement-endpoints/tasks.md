## 1. Runtime limits

- [ ] 1.1 `[http] max_body_bytes` and `idle_timeout_ms` in the configuration schema, the local, test and docker files and `BASE_CONFIG`; unit tests for the timeout's bounds and multiple
- [ ] 1.2 Body limit middleware with 413 problem details, Bun's cut-off lifted; unit tests for declared, chunked and exact-limit bodies
- [ ] 1.3 `idleTimeout` from configuration; integration test: a silent connection is closed after the timeout
- [ ] 1.4 Validation problems from `defaultHook` with pointers and parameters; unit tests for several invalid fields, an unknown member, a query parameter and a body that is not JSON

## 2. Endpoints

- [ ] 2.1 `IConversionService` and `POST /api/v1/conversions`; unit tests for the EPSG example both ways, the same frame, the origin rules and coordinate validation
- [ ] 2.2 `IMeasurementService` and `POST /api/v1/geodesy/distance`, `/destination` and `/area`; unit tests for each method, the azimuth rules, references and bounds

## 3. Documentation

- [ ] 3.1 OpenAPI 3.1 document at `/api/v1/openapi.json` with the problem component schemas; integration tests: valid per `@scalar/openapi-parser`, every route present, problem responses described
- [ ] 3.2 Scalar reference at `/docs`; test that it answers HTML loading the document
- [ ] 3.3 `docs/development.md`: the API base, `/docs`, `/api/v1/openapi.json` and the new configuration keys

## 4. Verification

- [ ] 4.1 `scripts/test.sh` passes, the end-to-end group included
