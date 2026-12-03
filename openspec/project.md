# Location MCP — project specification

The general spec: what the system is, the conventions every change follows, the security baseline and the content rules. Capability specs live in `openspec/specs/`, work in flight in `openspec/changes/`, and the stages in `openspec/ROADMAP.md`.

## Purpose

A prototype MCP server for location services. An AI host — Claude Code, VS Code, Cursor, MCP Inspector and the like — connects to the MCP server, which turns protocol requests into calls to a small location service: coordinate conversion, geodesic measurements and saved places.

The MCP server is the point of the prototype and exercises as much of the protocol as the domain supports. The location service behind it stays deliberately simple. The repository is built spec-first with OpenSpec, entirely by AI agents.

## Components

- **location-mcp** — the MCP server: Rust, Tokio, rmcp. Transports: stdio for hosts that launch it, Streamable HTTP at `http://127.0.0.1:43261/mcp` for hosts that connect to it.
- **location-service** — the REST API: Bun, TypeScript, Hono, TypeORM, at `http://127.0.0.1:43260/api/v1`, with its OpenAPI document and reference UI.
- **map view** — an MCP Apps view, a Leaflet map built with Bun in `service/apps/map-view` and embedded in the MCP server, which hosts that render MCP Apps open with the place tools' results.
- **PostgreSQL** — storage for places and batch jobs, at `127.0.0.1:43262` from the host.
- **Demo host** — a terminal MCP host on the rmcp client. It drives the server in either protocol era, answers elicitations, follows tasks and subscriptions, and runs the end-to-end tests.

The MCP server calls the service over REST and follows one server-sent event stream from it for job progress and place changes. Ports 43260–43269 belong to the project: 43263 is the location service instance of the MCP integration tests, and 43264–43269 are reserved. Everything is published on 127.0.0.1 only.

## MCP protocol target

- Primary revision: 2026-07-28 — stateless requests with `server/discover`, per-request `_meta`, multi-round-trip requests (MRTR), `subscriptions/listen` and the Tasks extension.
- Clients that negotiate 2025-11-25 keep working: initialize handshake, sessions, server-initiated requests.
- What 2026-07-28 deprecates — sampling, roots and logging — is offered only to 2025-11-25 clients and documented as deprecated, with the SEP that deprecated it. Nothing on the modern path depends on it.
- Extensions: Tasks (`io.modelcontextprotocol/tasks`) for long-running conversions, and MCP Apps (`io.modelcontextprotocol/ui`) for an interactive map.
- Features degrade by capability: when a client lacks elicitation, tasks, sampling or an extension, the server falls back to a documented behavior rather than failing the request, and a host without MCP Apps gets the same results without the map.
- Claude Code is the reference host for acceptance testing.

## Domain conventions

- Datum WGS 84 throughout. Angles in decimal degrees, lengths and heights in meters, durations in milliseconds.
- LLH: geodetic latitude in [-90, 90], longitude in [-180, 180], ellipsoidal height. ECEF: Earth-centered, Earth-fixed X, Y, Z (EPSG:4978). ENU: East, North, Up in the local tangent plane of an LLH origin.
- Distances are ellipsoidal geodesics unless a method says otherwise: haversine on the mean sphere, or the straight chord between ECEF points.
- Azimuths run clockwise from true north, in [0, 360).

## Repository layout

- `service/` — Bun workspace: the location service, its packages and the map view.
- `mcp/` — Cargo workspace: the MCP server and its crates, and the demo host.
- `config/` — TOML configuration for every app and environment.
- `scripts/` — Bash entry points, run natively on Linux and macOS and through Git Bash on Windows.
- `samples/` — coordinate files for trying the batch tools.
- `docs/` — documentation beyond the README.
- `openspec/` — this spec, capability specs, changes, roadmap.
- `artifacts/` (build output) and `deploy/` (packaged binaries) are untracked.

## Engineering conventions

- **Versions.** Platforms and tools — Rust, Bun, PostgreSQL, container base images, the OpenSpec CLI — are pinned by major line. Packages are exact through lockfiles, on their latest stable release. The design of the change that adds a dependency names it with its reason, and names any exception: an older major, a prerelease.
- **Formatting.** Tabs wherever the language allows them, Markdown included; YAML, which forbids tabs, is indented with spaces. LF everywhere — `.gitattributes` enforces it whatever the local Git settings. Lockfiles and generated files keep their generator's format.
- **Types.** TypeScript is strict and annotated explicitly — parameters, return types, variables and members — even where inference would do. Rust builds with Clippy warnings denied.
- **Service layering.** Fluent Hono route modules with Zod schemas → services → repository interfaces → TypeORM, with entities mapped through `EntitySchema` rather than decorators. Classes depend on interfaces registered in an Awilix container.
- **MCP layering.** A REST client crate behind a trait, the MCP surface in a library crate, and a thin binary that loads configuration and runs the transports. Components depend on traits wired at one composition root.
- **Configuration.** No environment variables. Each app reads a TOML file passed with `--config` and validates it at startup; everything else is a constant. The one exception is the official PostgreSQL image, which accepts only environment variables, set inline in `compose.yaml`.
- **Errors.** The REST API answers with RFC 9457 problem details and never leaks internals. The MCP server reports tool failures as tool results with `isError` and keeps protocol errors for protocol violations.
- **Logs.** Structured. The MCP server logs to stderr; stdout belongs to the stdio transport.
- **Build output and versions.** Build output goes to `artifacts/`. `scripts/build.sh` assembles `deploy/`; binaries and packages carry no version in their names. `deploy/VERSION` records the commit (`git describe --always --dirty`) and the UTC build time; container images carry the same file.
- **Git.** One branch per stage, `feature/<what-it-delivers>` or `bugfix/<what-it-fixes>`, rebased onto `main` and merged with `--no-ff` and the default merge message, so history stays semi-linear. Commits are atomic.
- **OpenSpec.** A stage is an umbrella change that opens its branch. On a multi-commit branch the umbrella carries proposal, design and tasks (`skip_specs: true`), and each commit carries and archives its own change with the spec deltas it implements; all of them are drafted in the branch's first commit, so the stage is approved as a whole. A small branch carries a single change. The branch's last commit archives the umbrella.

## Testing

`scripts/test.sh` runs everything; flags select a subset.

- Static: formatting, lint and type checks in both workspaces.
- Unit: pure logic, and classes against mocked interfaces; no network, no database.
- Property-based: geodesy invariants such as conversion round trips.
- Integration: the service against a real PostgreSQL (a dedicated test database in the Compose instance); the MCP server against an in-process MCP client, once per protocol era.
- Snapshot: the MCP surface — tool, prompt and resource-template listings — so contract changes are deliberate.
- End-to-end: the Compose stack driven by an MCP client over stdio and Streamable HTTP.

Tests live outside the sources and mirror their structure: `test/unit` and `test/integration` in each Bun app, `tests/unit` and `tests/integration` in each crate.

Tests wait on conditions with deadlines, never on fixed sleeps.

## Security baseline

- Nothing listens beyond 127.0.0.1 on the host; containers reach each other only on the Compose network.
- The Streamable HTTP endpoint checks `Origin` against an allowlist and rejects anything else with 403, against DNS rebinding. There is no authorization: this is a local prototype, and exposing the endpoint beyond localhost is out of scope.
- Batch tools read files only from allowlisted directories — configuration, plus the client's roots on the legacy path — after canonicalization, so no traversal and no symlink escape, and within size and point-count limits.
- Every external input is validated at the boundary: Zod schemas in the service, typed schemas in the MCP server. Requests have body-size limits and timeouts.
- Database access goes through TypeORM with bound parameters; no SQL is assembled from input.
- State that a client echoes back to the server (MRTR `requestState`) is sealed with an HMAC; the key is generated per process unless configuration supplies one.
- No secrets in the repository. The only credentials are the local PostgreSQL ones in `config/` and `compose.yaml`, valid for this stack only.
- Clients never see stack traces or internals in errors. Logs carry request payloads only at debug level.
- Dependencies come from the official registries through committed lockfiles.

## Content rules

- No personal data in code, docs, samples or commit messages: no names, emails, phone numbers or addresses of people. The copyright line in `LICENSE` is the only attribution.
- Sample data is synthetic or public fact — capital cities, well-known landmarks — never a location tied to a person.
- Third-party assets only under MIT-compatible licenses, with attribution where the license requires it.
- Copy is technical and concise, without marketing claims.

## Non-goals

- Authorization for the HTTP transport, multi-tenancy, horizontal scaling.
- PostGIS, geocoding through external providers.
- Production hardening beyond the security baseline.
