## 1. Persistence

- [x] 1.1 `EntitySchema` and migration for jobs; verify the migration applies to `location_test` and reverts
- [x] 1.2 `IJobRepository` with the conditional updates and the recovery queries; integration tests against `location_test`, a lost race included

## 2. Runner and service

- [x] 2.1 `[jobs]` in the configuration schema, the local, test and docker files and `BASE_CONFIG`; unit tests for the bounds
- [x] 2.2 `IJobRunner`: queue, slots, abortable delay, progress cadence, completion, failure, cancellation, recovery, stop; unit tests against mocks
- [x] 2.3 `IJobService`, startup recovery in `main.ts` and the shutdown order in `RunningService`; unit tests for the problem mapping

## 3. Endpoints

- [x] 3.1 `POST /api/v1/conversions/batch`, `GET /api/v1/jobs/{id}`, `GET /api/v1/jobs/{id}/result` and `DELETE /api/v1/jobs/{id}`; unit tests with mocks; integration tests for the lifecycle, progress, results, cancellation, concurrency, the undelayed single conversion, restart and shutdown
- [x] 3.2 `docs/development.md`: the `[jobs]` keys; verify `scripts/test.sh` passes
