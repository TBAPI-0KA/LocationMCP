## Why

The location service needs a runnable skeleton before any domain logic lands: a Bun workspace whose toolchain is enforced from the first line, configuration from a file, health endpoints that prove the database connection, and a test runner the later stages only extend.

## What Changes

- Bun workspace in `service/` with one app, `apps/location-service`, and shared TypeScript, ESLint and Biome settings.
- Configuration read from the TOML file passed with `--config` and validated with Zod; Bun's `.env` loading is turned off.
- Hono application factory with request logging, RFC 9457 problem details for unknown routes and unhandled errors, `GET /health` and `GET /health/ready`.
- TypeORM data source for PostgreSQL, Awilix composition root, pino logging, graceful shutdown, version reporting from `VERSION`.
- `compose.yaml` with PostgreSQL 19 on 127.0.0.1:43262 and a `location_test` database for integration tests.
- `scripts/test.sh` and `scripts/lib/common.sh`: static checks, unit and integration tests; the script starts the database when integration tests need it.

## Impact

- New capabilities: `service-runtime`, `dev-environment`.
- Development needs Bun 1.x and Docker with Compose.
