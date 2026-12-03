# Development

How to run, build and test Location MCP. Commands are run from the repository root in Bash; on Windows, use Git Bash.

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

A stdio host launches the server as a child process, so it needs a binary or an image on the host.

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

## Using the server from Claude Code

`.mcp.json` at the repository root declares two project servers:

- `location`: Streamable HTTP at `http://127.0.0.1:43261/mcp`, the stack's MCP container. Available after `scripts/up.sh`. Its `timeout` of 600000 ms lifts Claude Code's 60-second limit on an HTTP request, which a batch conversion answered as one call can exceed.
- `location-stdio`: the packaged binary, `deploy/location-mcp` with `deploy/location-mcp.local.toml`, launched by Claude Code over stdio. Available after `scripts/build.sh`; its tools call the stack's service on 127.0.0.1:43260, so the stack is up too.

Relative paths in `.mcp.json` resolve against the directory Claude Code is launched from, so start it from the repository root:

```bash
scripts/build.sh
scripts/up.sh
claude
```

On the first start Claude Code asks whether to use the servers of the project's `.mcp.json`; approve them. `/mcp` lists both servers with their state and tools; `claude mcp list` shows their state from the shell. Then ask for something the tools do, for example:

- "Convert latitude 48.8584, longitude 2.2945 to ECEF."
- "How far is the Eiffel Tower from Big Ben, and in which direction?"
- "Save the Eiffel Tower as a place tagged landmark, then list the places within 5 km of the Louvre."
- "Convert samples/capitals.csv to ECEF."

Claude Code negotiates protocol revision 2026-07-28 by default. To use 2025-11-25, with the initialize handshake and sessions, start it with `MCP_PROTOCOL_NEGOTIATION=legacy claude`; the tools answer the same. The variable belongs to Claude Code: the server reads no environment variables.

Claude Code offers the listed places as `@` mentions and lets the model list and read resources. It documents no support for resource templates, completion or resource subscriptions; the integration tests cover those in both protocol eras.

## Resources and change notifications

Places and batch jobs are resources, all `application/json`; each read answers one text content with the service's JSON of the place, the job or the job's converted points:

| URI                           | Listed by `resources/list` | What it holds                                        |
| ----------------------------- | -------------------------- | ---------------------------------------------------- |
| `location://places/{id}`      | yes, 50 per page           | A saved place.                                       |
| `location://jobs/{id}`        | no, a template only        | A batch job: status, frames, `processed` of `total`. |
| `location://jobs/{id}/result` | no, a template only        | The converted points of a completed job.             |

`resources/templates/list` lists the three templates. A listed place has the place name as `name` and `title`, its description, or its coordinates in words when it has none, and its `updatedAt` as `annotations.lastModified`; `nextCursor` continues the listing. Ids are UUIDs in the lowercase form the service writes.

Errors:

- An unknown place or job, or a URI that matches no template, is `-32602` with the URI in `data.uri`; clients of 2025-11-25 receive it as `-32002`.
- The result of a job that has not completed is `-32602` naming the job's status.
- A cursor the service cannot decode is `-32602`.
- While the service is unreachable, listings and reads answer `-32603` with "The location service is unavailable. Try again shortly."

For 2026-07-28 clients, `resources/list` and `resources/read` carry `ttlMs` 0 and `resources/templates/list` 300000, all with `cacheScope` `public`.

`completion/complete` completes the `id` of `location://places/{id}`: the ids of the places whose id, or whose name regardless of case, starts with the typed text, sorted by name, at most 100 with `total` and `hasMore` when more match. It looks at the first 1,000 places only. Any other reference or argument, job ids included, completes to nothing.

The results of `create_place`, `update_place`, `list_places` and `find_nearby_places` carry a `resource_link` to each place they return, after the text copy of the structured content.

The server follows the service's event stream, `/api/v1/events`, over one connection per process, and turns its events into notifications:

| Event                                         | Notifications                                                        |
| --------------------------------------------- | -------------------------------------------------------------------- |
| `place.created`                               | `notifications/resources/list_changed`                               |
| `place.updated`                               | `notifications/resources/updated` for `location://places/{id}`       |
| `place.deleted`                               | updated for `location://places/{id}`, then list_changed              |
| `job.progress`, `job.failed`, `job.cancelled` | updated for `location://jobs/{id}`                                   |
| `job.completed`                               | updated for `location://jobs/{id}` and `location://jobs/{id}/result` |
| `reset`, or events lost to a dropped stream   | list_changed, then updated for every URI any client follows          |

The follower connects in the background and reconnects by itself, so the server starts and serves while the service is down. How a host follows changes depends on its protocol era:

- **2026-07-28:** `subscriptions/listen` with `resourcesListChanged` and the `resourceSubscriptions` it wants. The first message acknowledges the part the server honors: `resourcesListChanged` and the URIs that match a template; `toolsListChanged` and `promptsListChanged` are left out, since both lists are fixed per build. Every notification carries the subscription id in `_meta`, and the stream misses no change after its acknowledgement: one that happens while the server acknowledges it is sent right after. Each stream is sent from a queue of its own, so a client slow to read delays no other, and a change still waiting there is not queued again: a place updated three times while its update waits arrives as one update. The stream lasts until the client cancels it or closes it; a stream that does not take a notification within 5 seconds is dropped and ends with the `subscriptions/listen` result, and the client listens again.
- **2025-11-25:** `resources/subscribe` and `resources/unsubscribe` per session, for the URIs that match a template. A session receives `notifications/resources/updated` for the URIs it subscribed to and `notifications/resources/list_changed` always, from its handshake until it closes. Its notifications wait in a queue of its own, as a stream's do, where a change still waiting is not queued again. A notification that a session fails to take within 5 seconds is lost for that session alone: it keeps its subscriptions and receives the next one, and no other client waits for it.

## Batch conversions

Two tools convert many points as one batch job of the service:

- `convert_points`: `from`, `to`, `points` (at least one, each in the members of `from`, as the `point` of `convert_coordinates`) and `origin`.
- `convert_file`: `path`, `to`, and optionally `from` and `origin`. The file declares its frame; a `from` that differs is an error.

`origin`, an LLH point, is required when either frame is `enu`, the file's included. When the call gives none, the tools ask the user for it, as Questions to the user describes, before they create a job: before reading the file when the call names `enu` in `from` or `to`, and right after parsing it when only the file's columns reveal ENU.

How a call is answered depends on the client:

- **2026-07-28 with the Tasks extension** (`io.modelcontextprotocol/tasks` in its capabilities): the call answers at once with a task whose `taskId` is the job's id, `status` `working`, `statusMessage` "Queued", `ttlMs` null and `pollIntervalMs` from `[tasks] poll_interval_ms`. `tasks/get` reads the job: `working` with "Converted N of M points", "point" when M is 1, while it runs, then `completed` with the tool result, also for a failed job, whose result is an `isError` one; a cancelled job is `cancelled`. `tasks/cancel` cancels the job and leaves a finished one as it is; `tasks/update` changes nothing. An id that is no job's is `-32602`. The service keeps the jobs, so a task outlives a restart of the server.
- **Any other client**, 2025-11-25 or 2026-07-28 without the extension: the call answers when the job ends. While the job runs, a request with a progress token receives `notifications/progress` with `progress` the converted points, `total` the job's points and "Converted N of M points"; over Streamable HTTP they arrive on the request's own response stream, before the result. The server follows the job through the service's event stream, and reads the job every `[tasks] poll_interval_ms` while the stream is down or after it resets. Cancelling the call, with `notifications/cancelled` or by closing the HTTP response, cancels the job, even while a progress notification waits for a client that stopped reading; so does a failure of the service that ends the call while the job runs.

A completed job answers with the job and, for at most 100 points, the converted points as structured content; a text summary; and `resource_link` items to `location://jobs/{id}/result` and `location://jobs/{id}`. A larger result stays in the service and is read through the first link. A failed or cancelled job answers with an `isError` result and a link to the job.

`convert_file` reads only regular files inside `[files] roots`. A relative path is taken from the server's working directory; the path is canonicalized with every link resolved, so `..` segments and symbolic links cannot leave the roots. A file larger than `[files] max_bytes`, or with more points than `[files] max_points`, is refused. Errors name the problem, and for a path outside the roots the allowed directories, never where the path led.

- `.csv`: a header row whose names, trimmed and in any case, decide the frame: `latitude`, `longitude` and optionally `height` (0 when absent) for `llh`; `x`, `y`, `z` for `ecef`; `east`, `north`, `up` for `enu`. Other columns are ignored, columns of two frames are an error, and quoted fields follow RFC 4180. Blank lines are skipped; an error names the file's line and the column.
- `.geojson` and `.json`: RFC 7946 GeoJSON, a FeatureCollection, a Feature or a bare geometry. `Point` and `MultiPoint` positions are read in document order as `llh`, longitude first and the height third when given; any other geometry is an error naming the feature's index, and a position that is no pair or triple names the feature and, within a `MultiPoint`, the point, counted from 0.

A point that the service rejects is named the same way, after `path`: ``path: line 7: `latitude`: Too big: expected number to be <=90`` for a CSV file, and `feature 3` or `feature 10, point 1` instead of the line for GeoJSON; `convert_points` names it by its index, as `points[5].latitude`.

The samples in `samples/`, public facts and a synthetic grid:

| File                | Frame  | Points | What it holds                                                            |
| ------------------- | ------ | ------ | ------------------------------------------------------------------------ |
| `capitals.csv`      | `llh`  | 40     | Capital cities with `name`, `latitude`, `longitude` and `height`.        |
| `capitals-ecef.csv` | `ecef` | 40     | The same cities in ECEF, converted once with the service's own geodesy.  |
| `landmarks.geojson` | `llh`  | 12     | Ten landmarks as `Point` features and one `MultiPoint` of two summits.   |
| `grid-1000.csv`     | `llh`  | 1000   | A synthetic grid; about 20 seconds at the shipped 20 ms per point.       |

The native binary started from the repository root and the Compose container both resolve `samples/capitals.csv`: the local configuration allows `../samples` relative to its own directory, and Compose mounts `samples/` read-only at `/workspace/samples` with `/workspace` as the container's working directory. The container sees no other host directory.

In Claude Code, which negotiates 2026-07-28 and supports the Tasks extension, ask for a conversion of `samples/grid-1000.csv`: the footer shows one MCP task while the job runs, and `/tasks` lists it with its status message; stopping it there cancels the job. With `MCP_PROTOCOL_NEGOTIATION=legacy` the same request is one call that returns when the job ends.

## Prompts

Three prompts start common tasks from a host's prompt menu. Prompt arguments are single tokens, so places are given by id, which completion finds by name; the messages are the same in both protocol eras.

| Prompt           | Arguments                                              | What it asks the model to do                                                                                                                       |
| ---------------- | ------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| `convert-file`   | `path`, `to` (`llh`, `ecef` or `enu`)                  | Convert the file with `convert_file` and summarize the result: the point count, the extent and a few converted points.                             |
| `explore-place`  | `place` (an id), `radius` (meters, 10000 when omitted) | Find the saved places within the radius with `find_nearby_places` and describe them with their distances and bearings. The place is embedded.    |
| `compare-places` | `from`, `to` (ids)                                     | Measure the distance with the three methods of `measure_distance` and explain the differences. Both places are embedded as `location://places/{id}`. |

`prompts/get` reads each place through the service, which is also what embeds it. A missing argument, an unknown place, a `to` that is no frame and a `radius` that is not a number above 0 and at most 21,000,000 are `-32602` errors that name the argument; an unreachable service is `-32603` with a fixed message. `convert-file` does not open the file: `convert_file` checks the path when the model calls it. For 2026-07-28 clients `prompts/list` carries `ttlMs` 300000 and `cacheScope` `public`.

`completion/complete` completes `to` with the frames and `radius` with 1000, 5000, 10000 and 50000, and the place arguments with ids, matched by id or name as for `location://places/{id}`. It completes `path` with the `.csv`, `.geojson` and `.json` files under the `[files] roots` directories, at most 3 directory levels deep, as the path `convert_file` accepts: relative to the server's working directory when the file lies under it, absolute otherwise. Every completion is filtered by the typed prefix and holds at most 100 values.

In Claude Code the prompts are slash commands named after their server, listed as `/location:convert-file (MCP)` or `/location-stdio:convert-file (MCP)`. Typed or pasted, that whole name runs the prompt, `(MCP)` included, and so does `/mcp__location__convert-file`; without `(MCP)` it is an unknown command. The arguments follow, separated by whitespace, in the order the prompt lists them:

```text
/location:convert-file (MCP) samples/capitals.csv ecef
/location:explore-place (MCP) 0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90 5000
/location:compare-places (MCP) 0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90 0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91
```

Ask for `list_places` first to get ids. Claude Code documents no argument completion, so the integration tests cover it in both protocol eras.

## Questions to the user

Two calls ask the user with a form, through form-mode elicitation:

- **The ENU origin.** `convert_coordinates`, `convert_points` and `convert_file`, called with `from` or `to` `enu` and no `origin`, ask for it: `latitude` (-90 to 90) and `longitude` (-180 to 180), both required, and `height`, 0 by default. The answer is the origin of the conversion. A decline, a cancel, or an answer that is no point in those ranges ends the call with an `isError` result naming `origin`, and the service is not called. The batch tools ask before they create a job, as Batch conversions describes.
- **The confirmation of a deletion.** `delete_place` reads the place, then asks with one boolean, `confirm`, false by default, and a message naming the place and its coordinates. `confirm` true deletes the place and answers `deleted` true with the place as it was; any other answer deletes nothing and answers `deleted` false with the place as it is, which is no error. An unknown id is an `isError` result naming it, without a question.

How the server asks depends on the client:

| Client                                    | How it is asked                                                                                                                                                                                                           |
| ----------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 2026-07-28, declares `elicitation`        | The call answers `input_required` with one `elicitation/create` request, under the key `origin` or `confirm`, and a sealed `requestState`. The client retries the call with the state and the answer in `inputResponses`. |
| 2025-11-25, declares `elicitation`        | An `elicitation/create` request during the call. Cancelling the call ends the question, and nothing changes.                                                                                                              |
| Declares no elicitation, or URL mode only | Not asked: the origin error, and the deletion without a question, the host's tool approval and the tool's destructive annotation standing in.                                                                             |

A `requestState` is signed with HMAC-SHA256 and holds only the question's name. It opens for 10 minutes, and only for a retry of the same tool with the same arguments; a retry whose state is missing, altered, expired or sealed for another call is asked again, not failed. A batch of a 2026-07-28 client with the Tasks extension gets its task only once the answer is in. The `[request_state]` section of Configuration sets the key.

Claude Code shows each question as a dialog in the terminal, in both protocol eras. Ask, for example, "Convert latitude 48.8606, longitude 2.3376 to ENU" without naming an origin, or for the deletion of a saved place.

## Deprecated features

MCP 2026-07-28 deprecates logging, sampling and roots through SEP-2577: they still work, but new implementations should not adopt them. The server offers them only to clients that negotiate an earlier revision, 2025-11-25 included, and nothing on the 2026-07-28 path depends on them. A 2026-07-28 client is not offered `describe_place`, finds no `logging` in `server/discover`, receives no log message whatever `io.modelcontextprotocol/logLevel` its `_meta` carries, and is never asked for its roots.

| Feature  | What it does here, for 2025-11-25 clients                                                 | The migration SEP-2577 recommends                              |
| -------- | ----------------------------------------------------------------------------------------- | -------------------------------------------------------------- |
| Logging  | `notifications/message` from the logger `location-mcp`, at the level each session sets.   | stderr, where the server already writes its structured logs.   |
| Sampling | `describe_place` asks the client's model for a one-sentence description of a saved place. | Calling a model API directly.                                  |
| Roots    | `convert_file` also reads the files inside the `file://` roots the client declares.       | Tool parameters or server configuration: here `[files] roots`. |

**Logging.** `initialize` declares `logging`. `logging/setLevel` sets the level of the session, `info` until the client sets one, and the session receives no message below it:

- `debug`: each tool call, with the size of its arguments in bytes.
- `info`: a batch job of the session's call, when it is submitted with its point count, and when it ends with how and after how many milliseconds; a place that the session's call creates, updates or deletes.
- `warning`: the service unreachable during the session's call; and, to every legacy session, the service's event stream disconnecting or connecting. Such a warning waits in the session's queue with its notifications, and one still waiting gives way to the next, so a session that falls behind learns where the stream stands.

No message carries the arguments or the results of a call.

**Sampling.** `describe_place` takes the `id` of a saved place and is listed only to a client that declared `sampling`; for any other client it does not exist, and a call is an unknown tool. It reads the place, sends `sampling/createMessage` with a system prompt asking for one factual sentence as a gazetteer would give it, the place as JSON in one user message, and a limit of 200 tokens, then stores the trimmed text as the place's description and returns the updated place. A refusal, an answer without text, and a text the service rejects store nothing and end in an `isError` result. It is not read-only, destructive, not idempotent and closed-world.

**Roots.** For a client that declared `roots`, `convert_file` sends `roots/list` on its first call of the session and keeps the answer until the client sends `notifications/roots/list_changed`. The local directories of the `file://` roots are allowed next to `[files] roots`, with the same checks: canonicalization with every link resolved, containment, a regular file, the limits. Roots of other schemes and directories that do not exist are ignored, and a client that does not answer within 10 seconds has no roots for that call. Calls do not wait for each other's request, and a call cancelled while the client answers stops at once, without reading its file or creating a job. The completion of the `path` argument of `convert-file` keeps to `[files] roots`.

A client's roots are paths of its machine. The Compose container sees none of them, so they widen only the native binary for stdio hosts.

The integration tests drive all three through an rmcp client in both protocol eras. A host on 2025-11-25 that supports them shows them too. Claude Code, started with `MCP_PROTOCOL_NEGOTIATION=legacy`, documents roots only: it answers `roots/list` with its launch directory and the added directories, so `location-stdio` converts coordinate files below them. Its documentation says nothing of sampling or logging.

## The map view

The server ships an MCP Apps view, a Leaflet map in one HTML document at `ui://location-mcp/map`. The document is built from `service/apps/map-view` and embedded in the binary at compile time; `resources/read` of the URI returns it with the MIME type `text/html;profile=mcp-app`, and the URI is not listed by `resources/list`. The tools that name it in their metadata open it with their results in a host that renders MCP Apps:

- The place tools, `list_places`, `find_nearby_places`, `create_place`, `update_place` and `delete_place`: each place as a marker labeled with its name, its coordinates, height, description and tags in its popup. A nearby search also draws its point and its radius as a geodesic circle, with each place's distance; a deleted place is drawn hollow.
- The measurement tools: `measure_distance` draws both points and the geodesic between them, labeled with the distance and its method, the azimuths in the popups of the ends; `find_destination` the origin, the destination and the geodesic from one to the other, with the distance and both azimuths; `measure_area` the polygon through the vertices with geodesic edges, labeled with the area and the perimeter. Paths are drawn along the geodesic, densified, and cross the antimeridian the short way.
- The conversion tools, `convert_coordinates`, `convert_points` and `convert_file`: each point where it lies, placed by its LLH side, or by its ECEF or ENU side converted in the view, an ENU point around the origin of the call or of the batch job, which is drawn as well. A popup gives the point in the frames the call carries. A batch of more than 100 points carries no points in its result: the view reads them from `location://jobs/{id}/result` through the host, when the host relays resource reads, and otherwise names that URI.

The view also asks its host for more, where the host announces it:

- A click on the map outside any shape opens a popup with "Places near here": the view calls `find_nearby_places` through the host, with the radius that reaches the farthest corner of the visible map, and draws the answer; "Back" returns to the first drawing.
- A click on a shape selects it, and the view tells the model about it with `ui/update-model-context`, so that a next prompt can refer to "this place".
- When the host offers full screen, a control switches to it and back.
- "OpenStreetMap" in the attribution opens its copyright page through the host.

MCPJam Inspector announces all four.

A host without MCP Apps ignores the metadata and receives the same text and structured results as before.

Hosts that render MCP Apps and reach a local server include MCPJam Inspector, the basic-host of the MCP Apps extension and VS Code with Copilot Chat. Claude Code does not render MCP Apps. To try the view in MCPJam Inspector:

1. Raise the stack with `scripts/up.sh`.
2. Start the inspector with `npx @mcpjam/inspector@latest`. It prints its address with a sign-in token; keep that link private.
3. Connect a server over Streamable HTTP at `http://127.0.0.1:43261/mcp`.
4. Open the Playground, pick a place tool in its tool panel, for example `list_places`, and run it: the result opens in the map, rendered as a host renders it, without a model. The Tools page shows the raw result only.

MCPJam Inspector ends a call after 10 seconds, so `samples/grid-1000.csv`, which the stack converts in about 20, cannot finish there; `convert_points` with more than 100 points shows the read through the host within that time. It also caps the views open at once, each run opening one per client pane: when it answers that it could not open the app, clear the Playground's chat.

The map is verified in MCPJam Inspector 3.27, which connects with the initialize handshake of 2025-11-25.

The map loads its tiles from OpenStreetMap inside the host's sandbox, so OpenStreetMap learns which area is viewed. The view's `_meta.ui.csp` declares that domain and no other. A land outline bundled in the view stays on screen when the tiles do not load, for example in a host that blocks them.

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

Its `[tasks]` section has `poll_interval_ms`, 1000: the `pollIntervalMs` of every task and the interval at which a call that waits for its job reads it while the event stream is down. It must be at least 250, the shortest interval Claude Code polls at.

Its `[request_state]` section is the only optional one, and the shipped files omit it. Its one key, `key`, is base64 of at least 32 bytes (`openssl rand -base64 32` makes one), and it seals the `requestState` of the questions asked 2026-07-28 clients. Without the section each process generates a key of 32 random bytes at startup, so a state opens only at the process that sealed it: a retry that reaches another process, or the same one after a restart, is asked again. Processes that share a configured key accept each other's states. A key that is not base64 or decodes to fewer than 32 bytes stops the server at startup, naming `request_state.key`.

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

**"Docker is not running".** Start Docker Desktop or the daemon and rerun the script.
