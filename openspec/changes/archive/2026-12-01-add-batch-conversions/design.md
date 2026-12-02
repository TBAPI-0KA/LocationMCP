## Context

The service's batch jobs (`batch-jobs`) are durable: they live in PostgreSQL, report `processed` of `total`, can be cancelled, and publish `job.progress` and final events on the event stream (`service-events`). `add-service-client` exposes them as `LocationService::submit_batch`, `get_job`, `job_result` and `cancel_job`, and the stream as `EventFeed`. `add-mcp-resources` serves `location://jobs/{id}` and `location://jobs/{id}/result`. This change adds the tools that create jobs and the two ways of following them. The umbrella (`mcp-server`) holds the tool annotations, the error policy and the two-eras table; this design holds what belongs to batches.

## Decisions

### Tool arguments

- `convert_points`: `from`, `to`, `points` and `origin`. `points` has at least one member, and its members follow `from`, as in `convert_coordinates`. The upper limit is the service's `max_points`; the server does not duplicate it, and the service's validation problem comes back as an `isError` result under the umbrella's error policy.
- `convert_file`: `path`, `to`, and the optional `from` and `origin`. The frame of the points comes from the file; a `from` that disagrees with it is an error, not a conversion of the wrong frame.

Both tools check the origin rule before creating a job, and then submit through `LocationService::submit_batch`. The check runs first against `from` and `to` of the call, so `convert_file` reads no file for a call that names `enu` without an origin; `convert_file` checks once more right after parsing, against the frame the file declares, since only the file tells an `enu` frame when `from` is absent.

The tools live in `tools::batch`. Their public functions `points_request` and `file_request` turn the arguments into the `BatchConversionRequest`, and are the unit tests' entry points; one private route builder shared by both answers with a task or with the call's result, as described below. `convert_points` reads its points with the helpers `convert_coordinates` uses, which `tools::geodesy` now shares with the batch tools: `source_points` checks every point against `from` and names the first one that does not match, and `checked_origin` is the origin rule of all three tools.

### Files

`FileAccess` is a trait in the server crate (`files`) with two operations:

- `read_points(path)`: resolves and reads a path argument and parses it, so the checks, the limits and the parsers sit behind the seam, and the tools receive the points (`SourcePoints`, whose `frame()` is the frame the file declares).
- `candidates(depth)`: the regular files in the roots and in their subdirectories down to `depth` levels, as canonical paths, without following links (`add-mcp-prompts` completes the `path` argument with it).

The tools receive it as `Arc<dyn FileAccess>`, and their unit tests use its mock.

The real implementation is `files::fs::FsFileAccess::new(roots, max_bytes, max_points)`:

- Roots come from `[files] roots`. The binary resolves each against the configuration file's directory and canonicalizes it with `dunce` at startup; a root that does not exist, or is not a directory, fails startup with a message naming it. `dunce::canonicalize` returns the usual `C:\…` path on Windows rather than the `\\?\` form, so comparing roots and files, and printing roots in errors, stays readable.
- A path argument is made absolute against the working directory, canonicalized with every symbolic link resolved, and accepted only when it is a regular file below a root (component-wise `starts_with`, not a string prefix). Canonicalizing before comparing is what makes `..` segments and symbolic links that point out of a root fail. The check takes the roots as a parameter, so `add-legacy-features` can widen them per call.
- A path that does not exist is not found only when it would lie below a root: its longest existing prefix is canonicalized and the rest applied by name. Anywhere else it is outside the roots, so that the answers tell nothing about whether files exist in other directories.
- The size is read from the file's metadata and checked against `max_bytes` before the file is opened, and the read stops after `max_bytes`. The point count is checked after parsing against `max_points`. The checks and the read run on Tokio's blocking pool.
- Every failure is a `FileError`, whose text follows `path: ` in an `isError` result: not found, not a regular file, outside the roots (naming the allowed directories), unreadable, too large, not UTF-8 text, an unsupported extension, a parse error, no points, or too many points. A parse error names the CSV line or the GeoJSON feature index. A message never echoes the canonical form of a path that resolved outside the roots.

The check and the open are two steps, so a file swapped between them is not excluded. The roots are the operator's own directories and the server is a local prototype, so the window is accepted; the read is bounded by `max_bytes` regardless.

### Formats

The extension decides, regardless of case: `.csv`, or `.geojson` and `.json`; any other extension is an error naming the supported ones. `files::parse(path, text, max_points)` dispatches to the parser and checks the point count for both; it skips a leading byte order mark.

CSV, read with the `csv` crate in header mode, so RFC 4180 quoting works. Header names are trimmed and compared case-insensitively. The columns present decide the frame:

| Frame | Columns | Optional |
|---|---|---|
| `llh` | `latitude`, `longitude` | `height` (default 0) |
| `ecef` | `x`, `y`, `z` | |
| `enu` | `east`, `north`, `up` | |

Columns of two frames are an error, as is a missing required column or a coordinate column named twice; other columns are ignored. Blank lines are skipped, values are trimmed, and every value must parse as a finite number. Line numbers in errors are the file's, with the header as line 1. The crate's own line count leaves out the blank lines it skips, so the parser counts the line of each record from the reader's byte offset as the records are read, scanning the text once. The crate's flexible mode stays off, so a record with the wrong number of fields is a parse error too.

GeoJSON, parsed with the `geojson` crate as RFC 7946 describes: a FeatureCollection, a Feature or a bare geometry. `Point` and `MultiPoint` geometries contribute their positions in document order; any other geometry type, and a feature without geometry, is an error naming the feature index (0 for a bare geometry or a single Feature) and the type. A position is `[longitude, latitude]` or `[longitude, latitude, height]`, and the frame is `llh`; a position of four numbers or more names its feature and, within a `MultiPoint`, its point, and one of a single number, which the crate itself rejects, is invalid GeoJSON. Invalid JSON or GeoJSON names its line, never serde's text.

The parsers are pure functions from text to `FilePoints`, the points in their frame and the `PointLocation` of each, and are unit-tested from strings. A location reads as the errors name it: `line 7` of a CSV file, `feature 3` of a GeoJSON file, and `feature 10, point 1` for a position of a `MultiPoint`, features and points counted from 0. The values go to the service as parsed; the service validates their ranges, and its problems map to `isError` results as usual, except that the request's `points` are not an argument of `convert_file`. `file_request` therefore returns a `PreparedBatch`, the job request with the locations of its points, and `run` passes them to `ToolFailure::service` in `Subject::file`: a problem at `#/points/5/latitude` reads ``path: line 7: `latitude`: …``, in the format of the parsers' own errors. `convert_points` keeps `points[5].latitude`.

### Job watcher

One component follows a job for the synchronous path: the `JobWatcher` trait in `batch::watcher`, implemented by `FeedJobWatcher` with `LocationService`, `EventFeed` and the poll interval injected. `run(request, progress, cancel)` answers an `Outcome`: `Completed`, `Failed` or `Cancelled` with the final job, or `Abandoned` when the call was cancelled.

1. `submit_batch`, then subscribe to the feed, then an initial `get_job`. The subscription precedes the read, so an event published between them is not lost; an event published before the subscription is covered by the read.
2. On each `job.progress` for the job id, report `processed` when it is greater than the last reported value; on a final event, end with the job. Events for other jobs are ignored. A read of the job is handled the same way.
3. While the feed is disconnected, and after it signals `Reset`, poll `get_job` every `[tasks] poll_interval_ms` until the feed is connected again. `Reset` and `Connected` each also trigger one `get_job` at once. A new subscriber is not told the feed's state, so the watcher polls from the start until a first signal tells it: `Connected` or any event means the feed is up, `Disconnected` or `Reset` that it is not. A feed that stops for good leaves polling.
4. When the cancellation token fires, call `cancel_job` and stop; a 409 (the job already finished) is ignored, and another failure is logged.

A read that fails because the service is unreachable or late is waited out, since the job goes on in the service; any other failure ends the call with the service's error, and the job, which nobody follows any more, is cancelled as in step 4. `batch::cancel_job`, which treats `job-finished` as done, is that cancellation for the watcher and for `tasks/cancel` alike.

The watcher reports through a callback, `Progress`, an `Arc` of a function from the job to a future that the watcher awaits, so reports arrive in order; the unit tests use a closure and the MCP layer a progress notification. A report races the cancellation token, so a client that stops reading cannot keep the call from seeing its cancellation. Progress is sent only when the request carries a progress token: `progress` is `processed`, `total` is the job's total, and `message` is "Converted N of M points", with "point" when M is 1; `batch::point_noun` chooses the noun wherever a text counts points. Values strictly increase, as the specification requires.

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

A failed job completes the task with an error result, because the extension reserves `failed` for JSON-RPC errors and a tool failure is a result. An id that is not a job (malformed, or answered 404 by the service) is `-32602`, through `resources::unknown_id_error`, the rule the resource reads follow. For a completed job, `tasks/get` builds the result from the job and, when it has at most 100 points, one `job_result` read.

`tasks/cancel` calls `cancel_job`; a job that has already finished leaves the task as it is. The answer is the extension's empty acknowledgement, the only one rmcp's `cancel_task` can give; the client sees the task's state through `tasks/get`. `tasks/update` accepts and ignores `inputResponses`, since these tasks never ask for input; it reads the job, so that an unknown id is `-32602` there too.

`batch::task` holds the mapping, pure functions from the job (and, once completed, its result points) to the task, unit-tested for every status: `created` for the answer to the call, `detailed` for `tasks/get`. Next to them are `get`, `cancel` and `update`, the handler's task methods over `&dyn LocationService`, as the resource handlers are.

### Result

On both paths a finished job gives a `CallToolResult` with:

- structured content: the job, and the converted points when the job has at most 100 points (`BatchOutput`, the output schema of both tools). A larger result stays in the service and is read through the resources, so the call result stays small, under Claude Code's output limit;
- two `resource_link` items, to `location://jobs/{id}/result` and `location://jobs/{id}`;
- a text summary of the job's status, the point count and the frames, for clients that ignore structured content and links. It comes first, then the links, and names the URI of the result.

A job that failed, or was cancelled during a synchronous call, gives an `isError` result with the job's error or a sentence saying it was cancelled, and a link to the job. A call cancelled by its client answers a fixed sentence, which the client no longer waits for.

`batch::result` builds the three results (`completed`, `failed`, `cancelled`) as pure functions. `batch::inline_points`, shared by the call and `tasks/get`, reads the points of a completed job of at most 100 points. The job links come from `resources::job_link` and `resources::job_result_link`, next to the place links, with the templates' names and titles.

`Batches` in `batch` holds what the batch tools and the task methods need besides the service: the `FileAccess`, the `JobWatcher` and the poll interval. The composition root builds it once and passes it to `LocationMcpServer::new(version, &service, &subscriptions, &batches)`; the event feed it builds is shared by the relay and the watcher.

### Configuration

```toml
[files]
roots = ["../samples"]
max_bytes = 4194304
max_points = 10000

[tasks]
poll_interval_ms = 1000
```

`max_points` equals the service's shipped limit; the service enforces its own. `config/location-mcp.local.toml` uses `roots = ["../samples"]`, and `config/location-mcp.docker.toml` uses `["/workspace/samples"]`. `scripts/build.sh` copies the local file into `deploy/`, and from there `../samples` is the repository's samples directory too, so the script needs no change. Startup validation: `roots` is non-empty, the limits are positive, and `poll_interval_ms` is at least 250 (`MIN_POLL_INTERVAL_MS`), the floor of Claude Code's polling clamp. `Config::parse` resolves the roots against the file's directory, a pure step its unit tests cover; `Config::load` canonicalizes them.

The server's instructions name the two tools, and say how a client follows a batch.

### Compose and Claude Code

Compose mounts `./samples` read-only into the MCP container at `/workspace/samples` and sets the container's working directory to `/workspace`. A relative path such as `samples/capitals.csv` then names the same file for the native binary started from the repository root and for the container. The container sees nothing of the host outside the mounted samples; the stdio binary reads any allowlisted host directory.

`.mcp.json` gives the `location` HTTP server `"timeout": 600000`. Claude Code ends HTTP requests after 60 seconds by default, and a synchronous batch on the legacy path lasts as long as the job: the 1,000-point sample takes about 20 seconds at the shipped delay, a service limit's worth of points several minutes. On 2026-07-28 a task avoids the limit.

### Samples

All are synthetic or public fact, as the content rules require.

- `capitals.csv`: about 40 capital cities with `name`, `latitude`, `longitude`, `height`. The usual first file to convert.
- `capitals-ecef.csv`: the same cities as `name`, `x`, `y`, `z`, to try ECEF input.
- `landmarks.geojson`: well-known landmarks as Point features with a `name` property, plus one MultiPoint feature, to try GeoJSON.
- `grid-1000.csv`: a synthetic 1,000-point LLH grid; at the shipped 20 ms per point it takes about 20 seconds, long enough to watch progress and to cancel.

The ECEF values are generated once from the LLH ones with the service's own conversion, `llhToEcef` of its geodesy package, rounded to millimeters. An integration test parses every sample, so none can rot.

### Tests

- Unit: CSV and GeoJSON parsing from strings (frames, headers, quoting, bad values with line numbers, geometry errors with indexes, the location of every point); the job → task mapping; the watcher against a mocked service and feed (progress order, fallback polling, `Reset`, cancellation cancelling the job, a failed read cancelling it too, a progress report that never ends while the call is cancelled); the tools against a mocked `FileAccess`; validation problems about the points of a file named by `path` and their location.
- Integration, over the in-process transport, with fakes for the service and the feed from the test tree:
	- `FileAccess` with temporary directories: `..` traversal, a symbolic link that escapes a root (skipped where the test cannot create one), a directory, a missing file, the size limit and the point limit. Windows creates symbolic links only with a privilege, so there a directory junction out of a root, which needs none, covers the escape as well, for an existing and a missing file behind it; that test skips only if even the junction cannot be created.
	- On 2026-07-28 with the extension: create, get while working, completed with result, a failed job, cancel, an unknown id.
	- The synchronous flow with progress notifications, on 2025-11-25 and on 2026-07-28 without the extension; cancelling the call cancels the job.
	- A point of a sample file that the service rejects, named by its CSV line, its GeoJSON feature, or its point within a `MultiPoint`, in both eras.
	- The tool listing snapshot with the two new tools, and a new snapshot of the capabilities, the same in both eras, with the extension.
- HTTP level: a synchronous call over Streamable HTTP whose response stream carries progress before the result, and one without a progress token that carries the result alone.
- End to end: the MCP container mounts `samples/` read-only, converts `samples/capitals.csv` over Streamable HTTP, and refuses a host file outside `samples/`.

## Dependencies

| Crate | Why |
|---|---|
| `csv` | CSV records with RFC 4180 quoting and header lookup |
| `async-trait` (server crate) | The `FileAccess` and `JobWatcher` traits, held as `Arc<dyn …>`; already in the workspace |
| `geojson`, without default features | RFC 7946 parsing of FeatureCollections, Features and geometries; its default `geo-types` conversions are not needed |
| `dunce` | Canonicalization that keeps the usual path form on Windows, so root comparison and messages read normally; in the server crate and the binary |
| `tempfile` (dev, server crate) | Temporary directories for the file access tests; already in the workspace |
| `junction` (dev, server crate, Windows only) | Creates the directory junction of the link escape test, which Windows allows without the symbolic link privilege |
| `location-mcp-server`, feature `mocks` (dev, binary crate) | The mocks of `FileAccess` and `JobWatcher` for the binary's HTTP tests |

rmcp needs no new feature: the Tasks extension, progress notifications and `resource_link` content are in the features already enabled.

`location-client` gains what its DTOs need here: `JsonSchema` for `Job` and `JobStatus`, part of the output schema; `Display` for `Frame`, its name as the service writes it; and `SourcePoints::frame`, `len` and `is_empty`.

## Risks

- [A file swapped between the allowlist check and the open] → the roots are the operator's own directories and the server is local; the check is on the canonical path, and the read is bounded by `max_bytes`.
- [Claude Code may not show progress or task text] → the status message carries the progress and `/tasks` lists the task; the integration tests assert the notifications themselves.
- [A synchronous batch outlasts Claude Code's 60-second HTTP limit] → `.mcp.json` raises the timeout; 2026-07-28 clients with the extension get a task.
- [The event feed drops or resets during a synchronous call] → the watcher polls `get_job` while the feed is down and after a reset, so a missed final event delays the result by at most one poll interval.
- [A task id gives access to a job's data] → job ids carry 74 random bits, and the server listens on localhost only, as the security baseline sets.
