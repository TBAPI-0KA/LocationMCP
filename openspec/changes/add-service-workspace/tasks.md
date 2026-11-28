## 1. Workspace and toolchain

- [ ] 1.1 Bun workspace root in `service/`: catalog versions, `bunfig.toml` (no `.env` loading, coverage under `artifacts/`), `tsconfig.base.json`, `eslint.config.ts`, `biome.json`
- [ ] 1.2 `apps/location-service` package wired to the shared settings

## 2. Runtime

- [ ] 2.1 Configuration schema, TOML loader and `--config` argument parsing
- [ ] 2.2 `VERSION` reader
- [ ] 2.3 Logger, Awilix composition root, TypeORM data source factory, database probe
- [ ] 2.4 Application factory: request logging, problem details, `GET /health`, `GET /health/ready`
- [ ] 2.5 Entry point with graceful shutdown
- [ ] 2.6 `config/location-service.local.toml` and `config/location-service.test.toml`

## 3. Database and test runner

- [ ] 3.1 `compose.yaml` with PostgreSQL 19 and the init script creating `location_test`
- [ ] 3.2 `scripts/lib/common.sh`, `scripts/test.sh` with `--static`, `--unit`, `--integration`, and the service's test module `scripts/lib/test-service.sh`

## 4. Tests

- [ ] 4.1 Unit: configuration validation and error messages, `VERSION` parsing, problem details mapping, `.env` being ignored
- [ ] 4.2 Integration: liveness, readiness against `location_test`, readiness failure against an unreachable database, shutdown with a request in flight
- [ ] 4.3 `scripts/test.sh` passes on a clean checkout
