## Context

The first code in `service/`. Everything here is scaffolding the domain stages build on, so the toolchain, the layering and the configuration contract are fixed now.

## Decisions

### Workspace

`service/` is a Bun workspace: `apps/location-service` now, `packages/*` from stage 2. Shared versions live in the root `catalog`, and members reference them with `catalog:`. The workspace root holds `tsconfig.base.json`, `eslint.config.ts`, `biome.json` and `bunfig.toml`.

### TypeScript 6 with typescript-eslint (exception to the versions policy)

The project requires explicit annotations everywhere, and only typescript-eslint enforces them on locals, parameters, callback parameters and class members (`typedef`, `explicit-function-return-type`, `explicit-module-boundary-types`, `explicit-member-accessibility`), on top of its type-checked rule sets. typescript-eslint 8.74 supports TypeScript below 6.1, and TypeScript 7.0 ships no JavaScript API at all, so TypeScript stays on its 6.0 line for both `tsc` and the linter. Biome formats and orders imports; its linter is off.

Rejected: TypeScript 7 with Biome as the only linter (`useExplicitType`, `useExplicitReturnType`, `useConsistentMemberAccessibility`) plus `isolatedDeclarations`. Every tool would stay on its latest major, but locals, callback parameters and literal-initialised fields would go unchecked.

Compiler options: `strict`, `exactOptionalPropertyTypes`, `noUncheckedIndexedAccess`, `noPropertyAccessFromIndexSignature`, `noImplicitOverride`, `noImplicitReturns`, `noFallthroughCasesInSwitch`, `useUnknownInCatchVariables`, `verbatimModuleSyntax`, `erasableSyntaxOnly`, `isolatedDeclarations` (with `declaration` and `noEmit`), `moduleResolution: bundler`, `types: ["bun"]`.

### Configuration

TOML parsed with `Bun.TOML.parse` and validated by a Zod schema whose objects are strict, so unknown keys fail. The path comes from `--config`; there is no default. `bunfig.toml` sets `env = false`, so `.env` files are never loaded. Sections: `[http]` (host, port, shutdown grace), `[database]` (host, port, name, user, password, connect and readiness timeouts), `[log]` (level). `config/location-service.local.toml` points at the Compose database, `config/location-service.test.toml` at `location_test`.

### Composition

An Awilix container in PROXY mode with a typed cradle, filled in one composition root. Lifetimes are explicit: the logger, the data source and the database probe are singletons. Route modules are registration functions that take the cradle; nothing else reaches into the container.

### HTTP

`createApp(cradle)` returns an `OpenAPIHono` app, so tests call `app.request()` without opening a port. Middleware logs one line per request; one error handler maps everything to RFC 9457 problem details (`about:blank` types for plain HTTP errors) and logs unexpected errors without returning them.

### Persistence

A TypeORM `DataSource` with the `pg` driver and `synchronize` off. Entities (as `EntitySchema`) and migrations arrive in stage 2. Readiness runs `SELECT 1` under a timeout.

### Shutdown

SIGINT and SIGTERM trigger one `shutdown()` routine: stop the server, wait for in-flight requests up to the grace period, destroy the data source, exit 0. Tests drive `shutdown()` directly, since Windows has no SIGTERM.

### Test database and runner

`compose.yaml` starts with PostgreSQL 19 alone; the app services join with the container stack. An init script creates `location_test`. `scripts/test.sh` runs Biome, ESLint and `tsc`, then `bun test` for `test/unit` and `test/integration`; before integration tests it starts the database if it isn't running, and stops it again afterwards. Each workspace plugs in through a module, `scripts/lib/test-<workspace>.sh`, that registers itself and defines its steps per group, so each workspace adds a file instead of editing the runner.

## Dependencies

| Package | Why |
|---|---|
| `hono` | HTTP framework with fluent routing, native on Bun |
| `@hono/zod-openapi` | Zod-validated routes that also generate the OpenAPI document |
| `zod` | Validation of configuration and requests |
| `awilix` | DI container with fluent registration and no decorators |
| `typeorm` | The ORM the project requires, used through `EntitySchema` |
| `pg` | PostgreSQL driver for TypeORM |
| `pino` | Structured JSON logs |
| `typescript` 6.0.x | Type checking; see the exception above |
| `eslint`, `typescript-eslint` | Enforcing explicit annotations and the type-checked rule sets |
| `@biomejs/biome` | Formatting (tabs, LF) and import ordering |
| `@types/bun` | Bun type definitions |
| `jiti` | Lets ESLint load its configuration from `eslint.config.ts` |

## Risks

- The `typedef` rule fights inference-heavy APIs: Hono route definitions and Zod schemas need explicit types. Route modules therefore declare routes inside registration functions, and from stage 2 schemas are typed against explicit DTO interfaces.
