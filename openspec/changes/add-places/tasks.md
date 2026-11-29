## 1. Persistence

- [ ] 1.1 `EntitySchema` for places and the first migration class, both listed in the data source options; verify the migration applies to `location_test` and reverts
- [ ] 1.2 Startup: connect and migrate before listening, exit 1 on failure, readiness without lazy initialization; integration tests through the entry point against an emptied schema, a migrated one and an unreachable database; `docs/development.md` notes that the service needs its database to start
- [ ] 1.3 `IPlaceRepository` with the conflict mapping, the keyset page and the bounding-box query; integration tests against `location_test`

## 2. Domain

- [ ] 2.1 `boundingBox` in the geodesy package; containment property, antimeridian and pole cases
- [ ] 2.2 `IPlaceService`: UUIDv7 ids, timestamps, trimming, conflicts, patch rules, nearby filtering and order; unit tests against a mocked repository

## 3. Endpoints

- [ ] 3.1 `routes/places.ts`: list, create, read, patch, delete, and nearby registered before `{id}`; unit tests with a mocked service for statuses, `Location`, validation and problem types; integration tests for pagination across deletions, the antimeridian and the pole
- [ ] 3.2 Verify the OpenAPI completeness test covers the new routes and `scripts/test.sh` passes
