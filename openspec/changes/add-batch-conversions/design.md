## Context

The service's batch jobs (`batch-jobs`) are durable: they live in PostgreSQL, report `processed` of `total`, can be cancelled, and publish `job.progress` and final events on the event stream (`service-events`). `add-service-client` exposes them as `LocationService::submit_batch`, `get_job`, `job_result` and `cancel_job`, and the stream as `EventFeed`. `add-mcp-resources` serves `location://jobs/{id}` and `location://jobs/{id}/result`. This change adds the tools that create jobs and the two ways of following them. The umbrella (`mcp-server`) holds the tool annotations, the error policy and the two-eras table; this design holds what belongs to batches.

## Decisions

### Tool arguments

- `convert_points`: `from`, `to`, `points` and `origin`. `points` has at least one member, and its members follow `from`, as in `convert_coordinates`. The upper limit is the service's `max_points`; the server does not duplicate it, and the service's validation problem comes back as an `isError` result under the umbrella's error policy.
- `convert_file`: `path`, `to`, and the optional `from` and `origin`. The frame of the points comes from the file; a `from` that disagrees with it is an error, not a conversion of the wrong frame.

Both tools check the origin rule first (before reading a file, before creating a job), and then submit through `LocationService::submit_batch`.

### Files

`FileAccess` is a trait in the server crate with two operations: resolve and read a path argument, and list the candidate files under the roots (`add-mcp-prompts` completes the `path` argument with it). The tools receive it as `Arc<dyn FileAccess>`, and their unit tests use its mock.

The real implementation:

- Roots come from `[files] roots`. The binary resolves each against the configuration file's directory and canonicalizes it with `dunce` at startup; a root that does not exist fails startup with a message naming it. `dunce::canonicalize` returns the usual `C:\…` path on Windows rather than the `\\?\` form, so comparing roots and files, and printing roots in errors, stays readable.
- A path argument is made absolute against the working directory, canonicalized with every symbolic link resolved, and accepted only when it is a regular file below a root (component-wise `starts_with`, not a string prefix). Canonicalizing before comparing is what makes `..` segments and symbolic links that point out of a root fail.
- The size is read from the file's metadata and checked against `max_bytes` before the file is opened. The point count is checked after parsing against `max_points`.
- Every failure is an `isError` result naming the problem: not found, not a regular file, outside the roots (naming the allowed directories), too large, too many points, or a parse error. A parse error names the CSV line or the GeoJSON feature index. A message never echoes the canonical form of a path that resolved outside the roots.

The check and the open are two steps, so a file swapped between them is not excluded. The roots are the operator's own directories and the server is a local prototype, so the window is accepted; the read is bounded by `max_bytes` regardless.

### Formats

The extension decides: `.csv`, or `.geojson` and `.json`; any other extension is an error naming the supported ones.

CSV, read with the `csv` crate in header mode, so RFC 4180 quoting works. Header names are trimmed and compared case-insensitively. The columns present decide the frame:

| Frame | Columns | Optional |
|---|---|---|
| `llh` | `latitude`, `longitude` | `height` (default 0) |
| `ecef` | `x`, `y`, `z` | |
| `enu` | `east`, `north`, `up` | |

Columns of two frames are an error, as is a missing required column; other columns are ignored. Blank lines are skipped, and every value must parse as a finite number. Line numbers in errors are the file's, with the header as line 1. The crate's flexible mode stays off, so a record with the wrong number of fields is a parse error too.

GeoJSON, parsed with the `geojson` crate as RFC 7946 describes: a FeatureCollection, a Feature or a bare geometry. `Point` and `MultiPoint` geometries contribute their positions in document order; any other geometry type, and a feature without geometry, is an error naming the feature index (0 for a bare geometry or a single Feature) and the type. A position is `[longitude, latitude]` or `[longitude, latitude, height]`, and the frame is `llh`.

The parsers are pure functions from text to a frame and its points and are unit-tested from strings. The values go to the service as parsed; the service validates their ranges, and its problems map to `isError` results as usual.

### Job watcher

One component follows a job for the synchronous path, with `LocationService` and `EventFeed` injected:

1. `submit_batch`, then subscribe to the feed, then an initial `get_job`. The subscription precedes the read, so an event published between them is not lost; an event published before the subscription is covered by the read.
2. On each `job.progress` for the job id, report `processed` when it is greater than the last reported value; on a final event, end with the job. Events for other jobs are ignored.
3. While the feed is disconnected, and after it signals `Reset`, poll `get_job` every `[tasks] poll_interval_ms` until the feed is connected again. `Reset` and `Connected` each also trigger one `get_job` at once.
4. When the cancellation token fires, call `cancel_job` and stop; a 409 (the job already finished) is ignored.

The watcher reports through a callback, so the unit tests use a closure and the MCP layer a progress notification. Progress is sent only when the request carries a progress token: `progress` is `processed`, `total` is the job's total, and `message` is "Converted N of M points". Values strictly increase, as the specification requires.

### Tasks

The server declares `io.modelcontextprotocol/tasks` with `enable_tasks()` from this change on. rmcp implements only the 2026-07-28 design of Tasks, so a 2025-11-25 client never sees a task: it gets the synchronous path.

A call becomes a task when the request is 2026-07-28 or later and `ctx.client_capabilities()` declares the extension. The tool then submits the job and answers `CreateTaskResult` at once:

- `taskId` is the job id. A job id is a UUIDv7 with 74 random bits, enough entropy for a task id, and the job is stored in the service. A task therefore survives a restart of the MCP server and needs nothing in its memory, which is what the statelessness decision of the umbrella requires.
- `status` is `working`, `statusMessage` is "Queued", `ttlMs` is null because the service keeps jobs, and `pollIntervalMs` comes from `[tasks] poll_interval_ms`. `createdAt` and `lastUpdatedAt` are the job's `createdAt` and `updatedAt`.

`tasks/get` reads the job and maps it:

| Job status | Task status | Carries |
|---|---|---|
| `queued`, `running` | `working` | `statusMessage` "Converted N of M points" |
| `completed` | `completed` | `result`: the tool result described below |
| `failed` | `completed` | `result`: an `isError` result with the job's error |
| `cancelled` | `cancelled` | |

A failed job completes the task with an error result, because the extension reserves `failed` for JSON-RPC errors and a tool failure is a result. An id that is not a job (malformed, or answered 404 by the service) is `-32602`. For a completed job, `tasks/get` builds the result from the job and, when it has at most 100 points, one `job_result` read.

`tasks/cancel` calls `cancel_job`; a job that has already finished leaves the task as it is, and the answer is that task. `tasks/update` accepts and ignores `inputResponses`, since these tasks never ask for input.

The mapping is a pure function from the job (and, once completed, its result points) to the task, unit-tested for every status.

### Result

On both paths a finished job gives a `CallToolResult` with:

- structured content: the job, and the converted points when the job has at most 100 points. A larger result stays in the service and is read through the resources, so the call result stays small, under Claude Code's output limit;
- two `resource_link` items, to `location://jobs/{id}/result` and `location://jobs/{id}`;
- a text summary of the job's status, the point count and the frames, for clients that ignore structured content and links.

A job that failed, or was cancelled during a synchronous call, gives an `isError` result with the job's error or a sentence saying it was cancelled.

### Configuration

```toml
[files]
roots = ["../samples"]
max_bytes = 4194304
max_points = 10000

[tasks]
poll_interval_ms = 1000
```

`max_points` equals the service's shipped limit; the service enforces its own. `config/location-mcp.local.toml` uses `roots = ["../samples"]`, and `config/location-mcp.docker.toml` uses `["/workspace/samples"]`. `scripts/build.sh` copies the local file into `deploy/`, and from there `../samples` is the repository's samples directory too, so the script needs no change. Startup validation: `roots` is non-empty, the limits are positive, and `poll_interval_ms` is at least 250, the floor of Claude Code's polling clamp.

### Compose and Claude Code

Compose mounts `./samples` read-only into the MCP container at `/workspace/samples` and sets the container's working directory to `/workspace`. A relative path such as `samples/capitals.csv` then names the same file for the native binary started from the repository root and for the container. The container sees nothing of the host outside the mounted samples; the stdio binary reads any allowlisted host directory.

`.mcp.json` gives the `location` HTTP server `"timeout": 600000`. Claude Code ends HTTP requests after 60 seconds by default, and a synchronous batch on the legacy path lasts as long as the job: the 1,000-point sample takes about 20 seconds at the shipped delay, a service limit's worth of points several minutes. On 2026-07-28 a task avoids the limit.

### Samples

All are synthetic or public fact, as the content rules require.

- `capitals.csv`: about 40 capital cities with `name`, `latitude`, `longitude`, `height`. The usual first file to convert.
- `capitals-ecef.csv`: the same cities as `name`, `x`, `y`, `z`, to try ECEF input.
- `landmarks.geojson`: well-known landmarks as Point features with a `name` property, plus one MultiPoint feature, to try GeoJSON.
- `grid-1000.csv`: a synthetic 1,000-point LLH grid; at the shipped 20 ms per point it takes about 20 seconds, long enough to watch progress and to cancel.

The ECEF values are generated once from the LLH ones with the service's own conversion. An integration test parses every sample, so none can rot.

### Tests

- Unit: CSV and GeoJSON parsing from strings (frames, headers, quoting, bad values with line numbers, geometry errors with indexes); the job → task mapping; the watcher against a mocked service and feed (progress order, fallback polling, `Reset`, cancellation cancelling the job); the tools against a mocked `FileAccess`.
- Integration, over the in-process transport, with fakes for the service and the feed from the test tree:
	- `FileAccess` with temporary directories: `..` traversal, a symbolic link that escapes a root (skipped where the test cannot create one), a directory, a missing file, the size limit and the point limit.
	- On 2026-07-28 with the extension: create, get while working, completed with result, a failed job, cancel, an unknown id.
	- The synchronous flow with progress notifications, on 2025-11-25 and on 2026-07-28 without the extension; cancelling the call cancels the job.
	- The tool listing snapshot with the two new tools.
- HTTP level: a synchronous call over Streamable HTTP whose response stream carries progress before the result.

## Dependencies

| Crate | Why |
|---|---|
| `csv` | CSV records with RFC 4180 quoting and header lookup |
| `geojson` | RFC 7946 parsing of FeatureCollections, Features and geometries |
| `dunce` | Canonicalization that keeps the usual path form on Windows, so root comparison and messages read normally |

rmcp needs no new feature: the Tasks extension, progress notifications and `resource_link` content are in the features already enabled.

## Risks

- [A file swapped between the allowlist check and the open] → the roots are the operator's own directories and the server is local; the check is on the canonical path, and the read is bounded by `max_bytes`.
- [Claude Code may not show progress or task text] → the status message carries the progress and `/tasks` lists the task; the integration tests assert the notifications themselves.
- [A synchronous batch outlasts Claude Code's 60-second HTTP limit] → `.mcp.json` raises the timeout; 2026-07-28 clients with the extension get a task.
- [The event feed drops or resets during a synchronous call] → the watcher polls `get_job` while the feed is down and after a reset, so a missed final event delays the result by at most one poll interval.
- [A task id gives access to a job's data] → job ids carry 74 random bits, and the server listens on localhost only, as the security baseline sets.
