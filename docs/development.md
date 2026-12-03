# Development

How to run, build and test Location MCP. Commands are run from the repository root in Bash; on Windows, use Git Bash.

What the MCP server offers, feature by feature, is in [mcp-features.md](mcp-features.md); connecting Claude Code and other hosts is in [client-setup.md](client-setup.md), and what to ask them in [prompt-examples.md](prompt-examples.md).

## Prerequisites

To run the stack:

- Docker with Compose v2 (`docker compose`), with the daemon running.
- Git: the scripts stamp the images with `git describe`.

To develop and test, additionally:

- Bun 1.x, for the service in `service/`, which the MCP integration tests also run, and for the map view, which is built with it and embedded in the MCP server's binary.
- Rust stable through [rustup](https://rustup.rs). `mcp/rust-toolchain.toml` pins the stable channel with rustfmt and Clippy, so rustup installs them on first use.
- curl, used by the MCP integration tests and the end-to-end tests.

## Repository layout

- `service/`: Bun workspace with the location service (`apps/location-service`) and the libraries it is built on (`packages/`), and the map view (`apps/map-view`), the MCP Apps view of the MCP server.
- `mcp/`: Cargo workspace with the MCP server: the `location-mcp` binary crate, the `location-mcp-server` library crate and the `location-client` crate, the client of the location service; and the `location-demo` crate, the [demo host](demo-host.md), a terminal MCP host on the rmcp client.
- `config/`: TOML configuration for every app and environment.
- `scripts/`: Bash entry points (`up.sh`, `down.sh`, `build.sh`, `test.sh`), their helpers in `lib/` and the shell tests in `tests/`.
- `openspec/`: the project spec, capability specs, changes in flight and the roadmap.
- `samples/`: coordinate files to try the batch tools with.
- `docs/`: documentation beyond the README.
- `compose.yaml`: the stack, at the repository root.
- `.mcp.json`: the MCP servers Claude Code offers when started at the repository root.
- `artifacts/`: build output (untracked). `deploy/`: the native MCP package (untracked).

## Running the stack

```bash
scripts/up.sh
```

The script:

1. Checks that Docker is running and that ports 43260, 43261 and 43262 are free on 127.0.0.1. Ports already published by this project's own containers do not count. It fails before building if one is busy.
2. Builds the service and MCP server images, stamping them with `VERSION`.
3. Starts PostgreSQL, the service and the MCP server, and returns once all three report healthy.

Everything is published on 127.0.0.1 only:

| Port  | What              | Address                      |
| ----- | ----------------- | ---------------------------- |
| 43260 | Location service  | `http://127.0.0.1:43260`     |
| 43261 | MCP server (HTTP) | `http://127.0.0.1:43261/mcp` |
| 43262 | PostgreSQL        | `127.0.0.1:43262`            |

The first build downloads base images and compiles the Rust server, which takes a few minutes. Running `up.sh` again keeps the database volume and recreates the two app containers.

Health endpoints:

- `GET http://127.0.0.1:43260/health`: liveness; `{"status":"ok","version":"<commit>","builtAt":"<UTC time>"}`.
- `GET http://127.0.0.1:43260/health/ready`: readiness; `{"status":"ready"}` when the database answers, otherwise a 503 problem document.
- `GET http://127.0.0.1:43261/health`: the MCP server; the version as plain text.

```bash
curl http://127.0.0.1:43260/health
curl http://127.0.0.1:43260/health/ready
curl http://127.0.0.1:43261/health
```

Stop the stack:

```bash
scripts/down.sh
scripts/down.sh --purge
```

`down.sh` removes the containers and the network and keeps the database volume. `--purge` also removes the volume, so the next `up.sh` starts with an empty database.

## The API reference

`http://127.0.0.1:43260/docs` is the Scalar API reference for the service, rendered from the OpenAPI document that `GET /api/v1/openapi.json` serves; open it in a browser to browse the endpoints and try them. The page loads its browser bundle from jsDelivr, pinned to one version, so only this page needs internet access; telemetry and the request proxy are off, and "try it" requests go from the browser straight to the service.

## The REST API

The service answers under `http://127.0.0.1:43260/api/v1`. Errors are RFC 9457 problem details (`application/problem+json`); a request that fails validation gets a 400 listing every invalid field, each with a JSON Pointer into the body (`pointer`) or the name of a query or path parameter (`parameter`).

- `POST /api/v1/conversions`: one point between `llh`, `ecef` and `enu`; `origin` is required when either frame is `enu`.
- `POST /api/v1/geodesy/distance`: `geodesic` (default), `haversine` or `chord`, with azimuths where defined.
- `POST /api/v1/geodesy/destination` and `POST /api/v1/geodesy/area`.
- `GET /api/v1/places` (pages of up to `limit` places; pass the returned `nextCursor` as `cursor` for the next page) and `POST /api/v1/places`; `GET`, `PATCH` and `DELETE /api/v1/places/{id}`. Names are unique regardless of case.
- `GET /api/v1/places/nearby?latitude=…&longitude=…&radius=…`: places within `radius` meters, nearest first, each with its geodesic distance.
- `POST /api/v1/conversions/batch`: up to `[jobs] max_points` points of one frame as a job. It answers 202 with the job and `Location: /api/v1/jobs/{id}`; the request is validated like a single conversion, each invalid field with its pointer (`#/points/3/latitude`).
- `GET /api/v1/jobs/{id}`: the job's `status` (`queued`, `running`, `completed`, `failed` or `cancelled`) and its progress, `processed` of `total` points; a failed job carries an `error`.
- `GET /api/v1/jobs/{id}/result`: the converted points in input order, only once the job is completed; before that it answers 409 `job-not-completed` with the job's `jobStatus`.
- `DELETE /api/v1/jobs/{id}`: cancels a queued or running job and answers it; repeating the request answers 200 again. A completed or failed job answers 409 `job-finished` with its `jobStatus`.
- `GET /api/v1/events`: server-sent events, one per change. `place.created`, `place.updated` and `place.deleted` carry the place, a deletion the place as it was; `job.progress`, `job.completed`, `job.failed` and `job.cancelled` carry the job as `GET /api/v1/jobs/{id}` answers it. Event ids are integers that keep increasing, across restarts too. A client that reconnects with `Last-Event-ID` gets the events it missed from the latest 1000; when they cannot continue from that id, the stream starts with a `reset` event, and the client resynchronizes over REST. A `: heartbeat` comment comes at once and then at half `idle_timeout_ms`. A client that falls more than 1000 events behind is disconnected.
- `GET /api/v1/openapi.json`: the OpenAPI 3.1 document, generated from the request and response schemas.

```bash
curl -X POST http://127.0.0.1:43260/api/v1/conversions -H 'Content-Type: application/json' \
  -d '{"from":"llh","to":"ecef","point":{"latitude":48.8584,"longitude":2.2945}}'
curl -X POST http://127.0.0.1:43260/api/v1/geodesy/distance -H 'Content-Type: application/json' \
  -d '{"from":{"latitude":48.8584,"longitude":2.2945},"to":{"latitude":51.5007,"longitude":-0.1246}}'
curl -i -X POST http://127.0.0.1:43260/api/v1/conversions/batch -H 'Content-Type: application/json' \
  -d '{"from":"llh","to":"ecef","points":[{"latitude":48.8584,"longitude":2.2945},{"latitude":51.5007,"longitude":-0.1246}]}'
curl http://127.0.0.1:43260/api/v1/jobs/<id>
curl http://127.0.0.1:43260/api/v1/jobs/<id>/result
curl http://127.0.0.1:43260/api/v1/openapi.json
```

Follow the event stream in one shell while creating places or running a batch in another; `-N` turns off curl's buffering, so each event shows as it arrives. After a disconnect, pass the id of the last event received to resume after it:

```bash
curl -N http://127.0.0.1:43260/api/v1/events
curl -N -H 'Last-Event-ID: <id>' http://127.0.0.1:43260/api/v1/events
```

## The MCP server for stdio hosts

A stdio host launches the server as a child process, so it needs a binary or an image on the host. [client-setup.md](client-setup.md) shows how to connect hosts to it; this section builds and runs it.

Native:

```bash
scripts/build.sh
```

This builds `location-mcp` and `location-demo` in release mode (`cargo build --release --locked --bin location-mcp --bin location-demo`) and assembles `deploy/`:

- `location-mcp` (`location-mcp.exe` on Windows), the server's binary.
- `location-mcp.local.toml`, its configuration (loopback only), copied from `config/`.
- `location-demo` (`location-demo.exe` on Windows), the [demo host](demo-host.md), and `location-demo.local.toml`, its configuration, copied from `config/`.
- `VERSION`, the stamp described under Versions.

The script fails if `deploy/` would contain sources, debug symbols or source maps. The service is not packaged natively; it ships as an image only. Run the binary from `deploy/`:

```bash
cd deploy
./location-mcp --config location-mcp.local.toml serve --transport stdio
./location-mcp --config location-mcp.local.toml serve --transport http
```

With `stdio` the server speaks MCP over stdin and stdout and logs to stderr. With `http` it serves Streamable HTTP at `http://127.0.0.1:43261/mcp`, the address in the configuration's `[http] bind` — the port of the stack's MCP container, so stop that container first. A third command, `healthcheck`, exits 0 when the HTTP transport answers `GET /health` at the configured address. Either way the tools call the location service at `[service] url`, the stack's service on `http://127.0.0.1:43260`; the server starts without it, and its tools answer that the service is unavailable until it is up.

From the image (built by `scripts/up.sh`, tagged `location-mcp`):

```bash
docker run -i --rm --network location-mcp_default \
  -v "$(pwd)/samples:/workspace/samples:ro" -w /workspace location-mcp serve --transport stdio
```

The image's entry point already passes `--config` with `config/location-mcp.docker.toml` baked in, so only the subcommand is given. Use `-i` and no `-t`: stdout carries the protocol. That configuration reaches the service by its Compose name, `location-service`, so the container joins the stack's network. It also allows `/workspace/samples` as the one directory batch conversions read, and the server does not start without it, so the samples are mounted there as in Compose; in Git Bash, prefix the command with `MSYS_NO_PATHCONV=1` (see Troubleshooting).

## Running from source

The service needs the Compose database, and both apps use the same ports as their containers. If the stack is up, stop just its app containers; otherwise start just PostgreSQL:

```bash
docker compose stop location-service location-mcp
docker compose up --detach --wait postgres
```

The service, with Bun:

```bash
cd service
bun install --frozen-lockfile
bun run --cwd apps/location-service start --config ../../../config/location-service.local.toml
```

The relative config path resolves against `service/apps/location-service`, where `bun run --cwd` runs the script. The service reports version `dev`, because there is no `VERSION` file next to `src/main.ts`. Stop it with Ctrl+C.

The service needs its database to start: before it listens, it connects and applies the pending migrations, each in its own transaction. When the database is unreachable or a migration fails, it logs the error and exits with status 1. In the stack, Compose starts the service only once PostgreSQL is healthy.

The MCP server, with cargo. It embeds the map view, so build that first; the build writes `artifacts/map-view/map.html`, which every cargo build needs:

```bash
cd service
bun install --frozen-lockfile
bun run --cwd apps/map-view build
cd ../mcp
cargo run --bin location-mcp -- --config ../config/location-mcp.local.toml serve --transport http
```

Use `stdio` instead of `http` for the stdio transport. Cargo's output goes to `artifacts/cargo`, not `mcp/target` (`mcp/.cargo/config.toml`).

Each app uses its `local` config: `config/location-service.local.toml` (database at `127.0.0.1:43262`) and `config/location-mcp.local.toml`.

## Configuration

Configuration lives in `config/<app>.<environment>.toml`:

| Environment | Used for                                                                     | Files                                                          |
| ----------- | ---------------------------------------------------------------------------- | -------------------------------------------------------------- |
| `local`     | An app run on the host: from source, or the native MCP binary.               | `location-service.local.toml`, `location-mcp.local.toml`       |
| `docker`    | Inside the Compose stack; baked into the images as the entry point's config. | `location-service.docker.toml`, `location-mcp.docker.toml`     |
| `test`      | Integration tests, against the `location_test` database.                     | `location-service.test.toml`, `location-service.mcp-test.toml` |

Each app takes its file with `--config <path>`. The option is required and has no default; a missing or invalid file stops the app at startup with a message. There are no environment variables, and the service ignores `.env` files (`service/bunfig.toml`). The one exception is the official PostgreSQL image, which can be configured only through environment variables; they are set inline in `compose.yaml`, with credentials valid for this local stack only.

The service's `[http]` section also sets two limits:

- `max_body_bytes`: the largest request body; a larger one is answered with 413 problem details, whether it declares its length or arrives in chunks. Bun's own limit is lifted so that this one answers.
- `idle_timeout_ms`: how long an idle connection is kept, a multiple of 1000 from 1000 to 89000. Bun takes whole seconds, and the event stream's heartbeat, which comes at half this value, has to come within the 45-second stall timeout of the MCP server's event feed. Bun applies it to a connection after its first request and checks every 4 seconds, so a connection closes up to 4 seconds late; a connection that never sends a byte is closed after about 12 seconds whatever the setting. The event stream turns it off for its own connection, because Bun does not count the stream's writes as activity, and back on once the stream ends.

The service's `[jobs]` section sets how batch conversions run:

- `max_points`: the most points one batch may carry; 10000 locally and in Docker, so that a full LLH batch stays under the 1 MiB body limit.
- `concurrency`: how many jobs run at once, 2; the others wait as `queued`.
- `point_delay_ms`: an artificial delay before each point, 20, so that the progress of a job can be watched; a 500-point batch takes about ten seconds. 0 turns it off.
- `progress_interval_ms`: how often, at least, the progress of a running job is stored, 500.

Jobs that were running when the service stopped become `failed` with the error `interrupted` at the next startup; queued ones resume.

The MCP server's `[http]` section also sets two limits:

- `max_body_bytes`: the largest request body, 1048576 (1 MiB); a larger one is answered with 413, whether it declares its length or arrives in chunks.
- `receive_timeout_ms`: how long a client may take to send the headers of a request, 30000, and then as long again for its body. A body that stalls is answered with 408, and a connection that has not sent complete headers in time is closed, an idle one between requests included. Responses are never timed, so a stream stays open as long as it needs.

The MCP server's `[service]` section names the location service its tools call:

- `url`: the service's root, an `http` URL: `http://127.0.0.1:43260` locally, `http://location-service:43260` in Docker. Any other scheme stops the server at startup, naming the key.
- `request_timeout_ms`: how long one request to the service may take, from sending it to reading the reply, 10000; it must be positive. A connection attempt gives up after 2 seconds.

The server opens no connection to the service at startup, so it starts and serves whether or not the service is up. A tool called while the service cannot be reached, or does not answer in time, answers with `isError` and the sentence "The location service is unavailable. Try again shortly."; the next call after the service comes up succeeds.

The MCP server's `[files]` section sets what `convert_file` reads:

- `roots`: the allowed directories, at least one. A relative entry resolves against the directory of the configuration file, so `../samples` reaches the repository's samples from `config/` and from `deploy/`; the Docker file uses `/workspace/samples`. Each root is canonicalized at startup, and one that does not exist, or is not a directory, stops the server with a message naming it.
- `max_bytes`: the largest file read, 4194304, checked before the file is opened.
- `max_points`: the most points one file may hold, 10000, the service's own limit.

Its `[tasks]` section has `poll_interval_ms`, 1000: the `pollIntervalMs` of every [task](mcp-features.md#batch-conversions) and the interval at which a call that waits for its job reads it while the event stream is down. It must be at least 250, the shortest interval Claude Code polls at.

Its `[request_state]` section is the only optional one, and the shipped files omit it. Its one key, `key`, is base64 of at least 32 bytes (`openssl rand -base64 32` makes one), and it seals the `requestState` of the [questions](mcp-features.md#questions-to-the-user) asked 2026-07-28 clients. Without the section each process generates a key of 32 random bytes at startup, so a state opens only at the process that sealed it: a retry that reaches another process, or the same one after a restart, is asked again. Processes that share a configured key accept each other's states. A key that is not base64 or decodes to fewer than 32 bytes stops the server at startup, naming `request_state.key`.

## Tests

```bash
scripts/test.sh
scripts/test.sh --static
scripts/test.sh --unit
scripts/test.sh --integration
scripts/test.sh --e2e
```

Without flags every group runs; flags combine (`scripts/test.sh --static --unit`). A failing step does not stop the run: a summary lists each result and the exit status is non-zero if any step failed.

| Group           | service (Bun)                                        | mcp (Cargo)                                      | scripts                   | stack              |
| --------------- | ---------------------------------------------------- | ------------------------------------------------ | ------------------------- | ------------------ |
| `--static`      | Biome format check, ESLint, `tsc --noEmit`           | `cargo fmt --check`, Clippy with warnings denied | -                         | -                  |
| `--unit`        | `bun test` on `test/unit`; no network, no database   | the `unit` test targets; no network, no files | `scripts/tests/*.test.sh` | -                  |
| `--integration` | `bun test` on `test/integration`, against PostgreSQL | the `integration` test targets: the tools, questions, resources, subscriptions, batch conversions, tasks, prompts and deprecated features in both protocol eras in-process, with snapshots of the tool, prompt and resource template listings and the capabilities, file access on temporary directories and the samples, HTTP transport with a listen stream and progress, CLI, stdio, the service client against a service instance, and the demo host's configuration files | - | - |
| `--e2e`         | -                                                    | -                                                | -                         | the Compose stack and `deploy/`, with the demo host's `e2e` test target against both |

The service's integration tests use the `location_test` database, which the Compose PostgreSQL creates when it initializes an empty volume. `scripts/test.sh` starts the `postgres` service when it is not running and stops it again on exit; a database that was already running is left running.

The MCP integration group needs Bun and the test database too. Before the Cargo integration tests, it starts a location service instance natively from the Bun workspace on 127.0.0.1:43263, with `config/location-service.mcp-test.toml` (the `location_test` database, batches slowed to 2 ms a point so that progress events show), and waits up to 30 seconds for `/health/ready`. It stops the instance when the group ends, whatever the outcome. When port 43263 is taken, or the instance exits or is not ready in time, the group fails without running the Cargo tests, with the instance's output. The tests never assume an empty database: the places they create carry unique names.

The end-to-end group takes the stack down, then:

- checks that `up.sh` refuses a busy port before it starts building;
- raises the stack with `up.sh` and checks that both apps report the current `git describe` version, that every published port is bound to 127.0.0.1, that neither app container runs as root and that the MCP container mounts `samples/` read-only;
- runs `scripts/build.sh` and checks that `deploy/` holds both binaries, their configurations and `VERSION` and no sources or symbols;
- runs the MCP end-to-end tests, `cargo test -p location-demo --test e2e --locked` from `mcp/`, as one check;
- runs `up.sh` a second time and checks that the database volume survived;
- stops the stack and checks that both apps exited with status 0;
- when the database volume did not exist before the run, runs `down.sh --purge` and checks that no container, network or volume of the project is left.

It then restores what it found: the stack up, only PostgreSQL up, or everything down. A database volume that existed before the run is kept. The group needs Docker, curl, Bun, Git and Cargo, and it rewrites `deploy/`.

The MCP end-to-end tests talk MCP only, through the demo host's client with a scripted user, against four targets: the stack's container over Streamable HTTP and the packaged server over stdio, started in the repository root, each with 2026-07-28 and 2025-11-25, as `config/location-demo.local.toml` names them. Each scenario runs once per target that it concerns, as a test named after both, such as `batches::stdio_2025_11_25`:

- the server's name, the version in `deploy/VERSION`, the negotiated revision and the capabilities of each era;
- the tool listing, the results of the geodesy tools and an invalid argument;
- the life of a place, its deletion confirmed, and the question for an ENU origin, answered and declined;
- resources, templates and completion, and the prompts with their completion;
- a batch conversion of `samples/capitals.csv`, a task on 2026-07-28 and progress on 2025-11-25, with its 40 points read from the job's result; the cancellation of `samples/grid-1000.csv`;
- a file outside the allowed directories, change notifications, and the map view's resource with the tools' metadata;
- on 2025-11-25 a log message and sampling, and over stdio a root that widens `convert_file`, refused on 2026-07-28;
- the packaged `location-demo`, with one command and with a session piped into it.

They run in parallel and never assume an empty database: each scenario deletes the places it creates, whose names start with `e2e-` and a unique token. Every wait has a deadline of 30 seconds. A plain `cargo test` leaves them out; with the stack up and `deploy/` built, `cargo test -p location-demo --test e2e` runs them alone.

Where tests live:

- Service: every app and package in `service/` keeps its tests in `test/unit/` and, where it needs a database, `test/integration/`, next to `src/`. From `service/`, `bun run test:unit` and `bun run test:integration` run that group across the whole workspace, and `bun run format` applies Biome's formatting. Coverage is written to `artifacts/coverage/service`.
- Map view: `service/apps/map-view/test/unit/`, run by the Bun suite like the other apps.
- MCP: in each crate, `mcp/crates/<crate>/tests/unit/` and `tests/integration/`, each mirroring that crate's `src/`. The end-to-end tests are the demo host's `mcp/crates/location-demo/tests/e2e/`, a target declared with `test = false`, one module per scenario. The insta snapshots are `mcp/crates/location-mcp-server/tests/integration/tools/snapshots/integration__tools__tool_listing.snap` with `integration__tools__tool_listing_with_sampling.snap` next to it, the listing of a legacy client that declared sampling, and `integration__prompts__prompt_listing.snap`, `integration__resources__resource_template_listing.snap` and `integration__server__server_capabilities.snap` in `mcp/crates/location-mcp-server/tests/integration/snapshots/`. The tool listings carry the map metadata of the tools that open the map, and the capabilities the `io.modelcontextprotocol/ui` extension. When a listing or the capabilities change, the test fails and writes the new value next to the snapshot as a `.snap.new` file; once the change is intended, that file replaces the snapshot.
- Scripts: `scripts/tests/<name>.test.sh`, standalone Bash scripts that exit non-zero on failure.

## Versions

Apps report the commit they were built from. The `VERSION` file holds one line: the output of `git describe --always --dirty` (`-dirty` marks uncommitted changes), a space and the UTC build time in ISO 8601, for example `a1b2c3d-dirty 2026-11-30T17:46:34Z`.

- `scripts/up.sh` writes it into both images, next to the app files.
- `scripts/build.sh` writes it to `deploy/VERSION`, next to the binary.
- Each app reads `VERSION` from the directory of its executable or entry point. When the file is absent, as when running the service from source or the MCP server through `cargo run`, the version is `dev`.

Both apps report it in `/health`; the MCP server also reports it in its `server/discover` reply.

## Troubleshooting

**`up.sh` reports a busy or reserved port.** The pre-flight checks 43260, 43261 and 43262 before building. "already in use" means another process listens on that port on 127.0.0.1, for example a service started from source: stop it. On Windows, "inside a port range reserved by Windows" means Hyper-V, WSL or Docker has reserved a range that includes the port. List the ranges:

```bash
netsh interface ipv4 show excludedportrange protocol=tcp
```

The ports are fixed, so a reserved range has to move before the stack can start. Restarting the WinNAT service from an elevated prompt (`net stop winnat`, then `net start winnat`) usually reassigns the dynamic reservations.

**Git Bash rewrites paths in docker commands.** Git Bash converts arguments that look like POSIX paths, so `/app/location-mcp` reaches Docker as a Windows path. Disable the conversion for the command:

```bash
MSYS_NO_PATHCONV=1 docker run --rm -i --entrypoint /app/location-mcp location-mcp --help
```

**`scripts/build.sh` fails on Windows with `rm -rf deploy` unable to remove a file.** The script starts with `rm -rf deploy`, which fails while any process runs `deploy/location-mcp.exe` or `deploy/location-demo.exe`, Claude Code's `location-stdio` server included. End the sessions that use it, or move the running file aside within the same volume, build again, and delete the moved file once nothing runs it. `artifacts/` is untracked build output, so it is a place for the moved file:

```bash
mv deploy/location-mcp.exe artifacts/location-mcp.replaced.exe
scripts/build.sh
```

**"Docker is not running".** Start Docker Desktop or the daemon and rerun the script.
