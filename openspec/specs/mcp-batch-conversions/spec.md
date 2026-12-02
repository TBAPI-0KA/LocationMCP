# mcp-batch-conversions Specification

## Purpose
Batch coordinate conversion through MCP: tools that convert many points, given in the call or in a CSV or GeoJSON file from an allowlisted directory, as service jobs that a client follows as a task or as one call with progress, and the samples to try them with.

## Requirements

### Requirement: Batch conversion tools

The server SHALL offer the tools `convert_points` and `convert_file`, closed-world and neither read-only nor destructive nor idempotent, because each call creates a job in the service. `convert_points` SHALL take `from`, `to`, `points` (at least one, in the `from` frame, with members as in `convert_coordinates`) and `origin`. `convert_file` SHALL take `path` and `to`, and optionally `from` and `origin`; when `from` is given it SHALL match the frame the file declares.

#### Scenario: Listing

- **WHEN** a client lists the tools
- **THEN** `convert_points` and `convert_file` are present with `readOnlyHint` false, `destructiveHint` false, `idempotentHint` false and `openWorldHint` false

#### Scenario: Points in the call

- **WHEN** a client calls `convert_points` with three LLH points and `to` `ecef`
- **THEN** the job is created in the service with those points, and the result holds three ECEF points in input order

#### Scenario: Frame mismatch

- **WHEN** a client calls `convert_file` with `from` `ecef` for a CSV file whose columns are `latitude` and `longitude`
- **THEN** the result is an `isError` result saying that the file declares `llh`, and no job is created

#### Scenario: No points

- **WHEN** a client calls `convert_points` with an empty `points` list
- **THEN** the call is rejected as invalid arguments and no job is created

#### Scenario: Invalid point in a file

- **WHEN** the service rejects the latitude of the point on line 7 of the CSV file a client converts with `convert_file`
- **THEN** the result is an `isError` result naming `path`, line 7 and `latitude`, as the file's own errors name a line

### Requirement: ENU origin for batches

`convert_points` and `convert_file` SHALL require `origin`, an LLH point, when either frame is `enu`, the file's included. A call without it SHALL ask as `mcp-elicitation` describes and go on with the answer, or answer with an `isError` result naming `origin` when the client lacks elicitation or the user declines, cancels or gives an invalid point; before any job or task exists, and before reading the file when the call names `enu`, else right after parsing it.

#### Scenario: Origin given

- **WHEN** a client calls `convert_points` with `from` `llh`, `to` `enu` and an `origin`
- **THEN** a job is created without a question, and the converted points are ENU coordinates relative to that origin

#### Scenario: ENU target without origin

- **WHEN** a client without elicitation calls `convert_points` with `to` `enu` and no `origin`
- **THEN** the result is an `isError` result naming `origin`, and no job is created

#### Scenario: ENU frame named without origin

- **WHEN** a client without elicitation calls `convert_file` with `from` `enu`, `to` `llh` and no `origin`
- **THEN** the result is an `isError` result naming `origin`, and the file is not read

#### Scenario: ENU file without origin

- **WHEN** a client without elicitation calls `convert_file` without `from` for a CSV file with `east`, `north` and `up` columns, `to` `llh` and no `origin`
- **THEN** the result is an `isError` result naming `origin`, and no job exists

#### Scenario: Origin missing, user answers

- **WHEN** a client that supports elicitation calls `convert_points` to `enu` without `origin`, and the user supplies an origin
- **THEN** the job runs with that origin

#### Scenario: Origin missing, user declines

- **WHEN** the user declines or cancels the question for the origin
- **THEN** the result is an `isError` result naming `origin`, and no job exists

#### Scenario: Task only after the answer

- **WHEN** a 2026-07-28 client that supports the Tasks extension calls `convert_points` to `enu` without `origin`
- **THEN** the first response is an input-required result and creates no task; a task is created when the retry carries the answer

### Requirement: Allowlisted directories

`convert_file` SHALL read only a regular file that lies, after its path is made absolute against the server's working directory and canonicalized with every symbolic link resolved, inside one of the directories of `[files] roots` or, for a client that negotiated a revision earlier than 2026-07-28 and declared `roots`, inside one of that client's roots as the `mcp-legacy-features` requirements describe, and SHALL answer any other path with an `isError` result that names the allowed directories.

#### Scenario: File inside a root

- **WHEN** a client calls `convert_file` with `samples/capitals.csv` and the server's working directory is the repository root
- **THEN** the file is read and converted

#### Scenario: Outside every root

- **WHEN** the path lies outside the configured roots and any client roots
- **THEN** the result is an `isError` result that names the allowed directories, and the file is not read

#### Scenario: Traversal out of a root

- **WHEN** a client calls `convert_file` with a path that starts inside a root and leaves it through `..` segments
- **THEN** the result is an `isError` result naming the allowed directories, and the file is not read

#### Scenario: Symbolic link out of a root

- **WHEN** a client calls `convert_file` with a path inside a root that is a symbolic link to a file outside every root
- **THEN** the result is an `isError` result naming the allowed directories, and the file is not read

#### Scenario: Directory

- **WHEN** a client calls `convert_file` with the path of a directory inside a root
- **THEN** the result is an `isError` result saying that the path is not a regular file

#### Scenario: Missing file

- **WHEN** a client calls `convert_file` with a path inside a root that does not exist
- **THEN** the result is an `isError` result saying that the file was not found

#### Scenario: Inside a client root

- **WHEN** a client that negotiated 2025-11-25 and declared `roots` calls `convert_file` with a file inside one of its roots that is not under a configured root
- **THEN** the file is read

#### Scenario: Client root ignored on 2026-07-28

- **WHEN** a client that negotiated 2026-07-28 calls `convert_file` with a file outside the configured roots
- **THEN** the result is an `isError` result that names the allowed directories, and no roots request was sent

#### Scenario: Link out of a client root

- **WHEN** a legacy client calls `convert_file` with a path inside its root that resolves through a symbolic link to a file outside every root
- **THEN** the result is an `isError` result that names the allowed directories

### Requirement: File limits

`convert_file` SHALL check a file's size against `[files] max_bytes` before reading it and the number of its points against `[files] max_points`, SHALL answer a file over either limit with an `isError` result naming the limit, and SHALL answer a file without any point, or with an extension other than `.csv`, `.geojson` or `.json`, with an `isError` result.

#### Scenario: File too large

- **WHEN** a client calls `convert_file` for a file larger than `max_bytes`
- **THEN** the result is an `isError` result naming `max_bytes`, and the file is not read

#### Scenario: Too many points

- **WHEN** a client calls `convert_file` for a file with one point more than `max_points`
- **THEN** the result is an `isError` result naming `max_points`, and no job is created

#### Scenario: Unsupported extension

- **WHEN** a client calls `convert_file` for a `.txt` file inside a root
- **THEN** the result is an `isError` result naming the supported extensions

### Requirement: CSV frames

`convert_file` SHALL read a `.csv` file with a required header row, names matched case-insensitively after trimming, and the columns SHALL decide the frame: `latitude`, `longitude` and optional `height` mean `llh`; `x`, `y`, `z` mean `ecef`; `east`, `north`, `up` mean `enu`. Columns of two frames SHALL be an error, and other columns SHALL be ignored.

#### Scenario: LLH columns

- **WHEN** a client converts a CSV file with the columns `name`, `Latitude`, `Longitude` and `height`
- **THEN** the points are read as `llh`, in file order, and `name` is ignored

#### Scenario: Two frames

- **WHEN** a CSV file has the columns `latitude`, `longitude` and `x`
- **THEN** the result is an `isError` result saying that the columns mix frames

### Requirement: CSV rows

`convert_file` SHALL read the rows of a CSV file as RFC 4180 records, SHALL skip blank lines, SHALL require every value to be a finite number, and SHALL answer an invalid row with an `isError` result naming the line.

#### Scenario: Quoted values

- **WHEN** a CSV file has a quoted `name` that contains a comma
- **THEN** the row is read as one record

#### Scenario: Bad value

- **WHEN** the value in the `longitude` column of line 7 is not a number
- **THEN** the result is an `isError` result naming line 7 and the column

#### Scenario: Blank lines

- **WHEN** a CSV file has blank lines between its rows
- **THEN** they are skipped and the points are those of the other rows

### Requirement: GeoJSON files

`convert_file` SHALL read a `.geojson` or `.json` file as RFC 7946 GeoJSON, a FeatureCollection, a Feature or a bare geometry. `Point` and `MultiPoint` geometries SHALL contribute their positions in document order, each position being longitude, latitude and an optional height in the frame `llh`. Any other geometry type SHALL be answered with an `isError` result naming the feature index and the type.

#### Scenario: Points and multipoints

- **WHEN** a client converts a FeatureCollection of two Point features and one MultiPoint feature with two positions
- **THEN** four points are converted, in document order, with longitude before latitude in each position

#### Scenario: Unsupported geometry

- **WHEN** the feature at index 2 of a FeatureCollection is a `LineString`
- **THEN** the result is an `isError` result naming feature 2 and `LineString`

#### Scenario: Height

- **WHEN** a position has three numbers
- **THEN** the third is the height in meters

#### Scenario: Declared frame

- **WHEN** a client passes `from` `ecef` for a GeoJSON file
- **THEN** the result is an `isError` result saying that the file declares `llh`

### Requirement: Batch results

When a batch job completes, `convert_points` and `convert_file` SHALL answer with structured content holding the job and, for a job of at most 100 points, the converted points; `resource_link` items to `location://jobs/{id}/result` and `location://jobs/{id}`; and a text summary. A job that fails SHALL be answered with an `isError` result carrying the job's error.

#### Scenario: Small batch

- **WHEN** a job of 40 points completes
- **THEN** the result's structured content holds the job and 40 converted points, and the result has the two `resource_link` items and a text summary

#### Scenario: Large batch

- **WHEN** a job of 1,000 points completes
- **THEN** the structured content holds the job without points, and the points are read through `location://jobs/{id}/result`

#### Scenario: Failed job

- **WHEN** the job fails in the service
- **THEN** the result is an `isError` result carrying the job's error, with a link to `location://jobs/{id}`

### Requirement: Tasks for batch conversions

For a 2026-07-28 request from a client that declares the `io.modelcontextprotocol/tasks` extension, `convert_points` and `convert_file` SHALL submit the job and answer a task whose `taskId` is the job id, with `status` `working`, `statusMessage` "Queued", `ttlMs` null and `pollIntervalMs` from `[tasks] poll_interval_ms`. The server SHALL declare the extension and SHALL keep no task state outside the service. Other clients SHALL NOT receive a task.

#### Scenario: Task created

- **WHEN** a 2026-07-28 client that declares the extension calls `convert_file` with `samples/grid-1000.csv`
- **THEN** the answer is a task with `status` `working`, `statusMessage` "Queued", `ttlMs` null, and the job's id as `taskId`

#### Scenario: Capabilities

- **WHEN** a client discovers the server's capabilities
- **THEN** the extensions include `io.modelcontextprotocol/tasks`

#### Scenario: Client without the extension

- **WHEN** a 2026-07-28 client that does not declare the extension calls `convert_points`
- **THEN** the call is answered with a tool result when the job ends, not with a task

#### Scenario: Earlier revision

- **WHEN** a 2025-11-25 client calls `convert_points`
- **THEN** the call is answered with a tool result when the job ends, not with a task

#### Scenario: Restart

- **WHEN** the MCP server restarts while a task is working
- **THEN** `tasks/get` with the same `taskId` still returns the task

### Requirement: Task status

`tasks/get` SHALL map the job's status: `queued` and `running` to `working`, with `statusMessage` "Converted N of M points"; `completed` to `completed`, with the tool result as `result`; `failed` to `completed`, with an `isError` result carrying the job's error; and `cancelled` to `cancelled`. An id that is not a known job SHALL be answered with the error -32602.

#### Scenario: Working

- **WHEN** a client reads a task whose job has processed 250 of 1,000 points
- **THEN** the task is `working` with `statusMessage` "Converted 250 of 1000 points"

#### Scenario: Completed

- **WHEN** a client reads a task whose job has completed
- **THEN** the task is `completed` and its `result` is the tool result with the job and the two `resource_link` items

#### Scenario: Failed job

- **WHEN** a client reads a task whose job has failed
- **THEN** the task is `completed` and its `result` is an `isError` result carrying the job's error

#### Scenario: Cancelled job

- **WHEN** a client reads a task whose job was cancelled
- **THEN** the task is `cancelled`

#### Scenario: Unknown task

- **WHEN** a client reads a task with an id that is no job's
- **THEN** the error is -32602

### Requirement: Task cancellation and updates

`tasks/cancel` SHALL cancel the task's job in the service, and SHALL leave a task whose job has already finished as it is. `tasks/update` SHALL accept `inputResponses` and ignore them, since these tasks never ask for input.

#### Scenario: Cancel a running task

- **WHEN** a client cancels a task whose job is running
- **THEN** the job is cancelled in the service, and `tasks/get` returns the task as `cancelled`

#### Scenario: Cancel a finished task

- **WHEN** a client cancels a task whose job has completed
- **THEN** the task stays `completed` with its result

#### Scenario: Update

- **WHEN** a client sends `tasks/update` with input responses for a working task
- **THEN** the call succeeds and the task is unchanged

### Requirement: Progress for synchronous calls

When a batch call is not a task, the server SHALL answer it when the job ends, and, while the job runs and the request carries a progress token, SHALL send `notifications/progress` with `progress` the number of processed points, strictly increasing, `total` the number of points, and `message` "Converted N of M points". The server SHALL keep following the job when the event stream is disconnected or has been reset, by reading the job at the `[tasks] poll_interval_ms` interval.

#### Scenario: Progress notifications

- **WHEN** a client calls `convert_file` with `samples/grid-1000.csv` and a progress token, without a task
- **THEN** it receives progress notifications with increasing `progress` and `total` 1000 before the result

#### Scenario: No progress token

- **WHEN** the request carries no progress token
- **THEN** no progress notification is sent and the result is the same

#### Scenario: Stream interruption

- **WHEN** the event stream drops while a synchronous call waits for its job
- **THEN** the call still returns the result after the job completes

#### Scenario: Over HTTP

- **WHEN** a client makes a synchronous call over Streamable HTTP with a progress token
- **THEN** the response stream carries the progress notifications before the result

### Requirement: Cancelling a synchronous call

When the client cancels a synchronous batch call, by `notifications/cancelled` on stdio or by closing the HTTP response stream, the server SHALL cancel the job in the service and stop following it, also while a progress notification waits for a client that stopped reading. When the call ends because the service fails while the job runs, the server SHALL cancel the job as well.

#### Scenario: Cancelled call

- **WHEN** a client cancels the call while the job is running
- **THEN** the job in the service ends `cancelled` and its `processed` changes no more

#### Scenario: Job already finished

- **WHEN** the client's cancellation arrives after the job completed
- **THEN** the job stays `completed`

#### Scenario: Progress not taken

- **WHEN** a client stops reading progress notifications and then cancels the call
- **THEN** the job in the service is cancelled

#### Scenario: Service failure

- **WHEN** reading the job fails while it runs, other than by the service being unreachable
- **THEN** the call ends with an `isError` result and the job in the service is cancelled

### Requirement: Batch configuration

The MCP server SHALL read `[files]` with `roots`, `max_bytes` and `max_points`, and `[tasks]` with `poll_interval_ms`, from its configuration file, resolve each root against the file's directory, canonicalize it at startup, and fail to start with a message naming a root that does not exist. The local configuration SHALL set `roots` to `["../samples"]`, the Compose one to `["/workspace/samples"]`.

#### Scenario: Relative root

- **WHEN** the server starts with `--config config/location-mcp.local.toml`
- **THEN** its allowed directory is the repository's `samples/`

#### Scenario: Deploy package

- **WHEN** the server starts from `deploy/` with the configuration copied there
- **THEN** its allowed directory is the repository's `samples/`

#### Scenario: Missing root

- **WHEN** a root of the configuration does not exist
- **THEN** the server exits with a non-zero status and a message naming that root

### Requirement: Sample files

The repository SHALL provide in `samples/` `capitals.csv` (about 40 capital cities as LLH, a first file to convert), `capitals-ecef.csv` (the same cities in ECEF), `landmarks.geojson` (landmarks as Point features plus one MultiPoint feature) and `grid-1000.csv` (a synthetic LLH grid of 1,000 points, about 20 seconds at the shipped per-point delay, long enough to watch progress or cancel). The samples SHALL hold public facts or synthetic data only, and `convert_file` SHALL accept each.

#### Scenario: Every sample converts

- **WHEN** `convert_file` converts each sample to `ecef` or `llh` as fits its frame
- **THEN** each call succeeds

#### Scenario: Frames

- **WHEN** `convert_file` reads `capitals-ecef.csv` and `capitals.csv`
- **THEN** their frames are `ecef` and `llh`, with the same number of points

#### Scenario: Grid size

- **WHEN** `convert_file` reads `grid-1000.csv`
- **THEN** the job has 1,000 points
