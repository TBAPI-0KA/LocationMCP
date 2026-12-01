## 1. Configuration and file access

- [x] 1.1 `[files]` and `[tasks]` in `location-mcp/src/config.rs`: parsing, roots resolved against the configuration file's directory and canonicalized with `dunce`, startup failure naming a missing root, validation of the limits; add both sections to `config/location-mcp.local.toml` and `config/location-mcp.docker.toml`; unit tests for parsing, relative resolution and invalid values
- [x] 1.2 `FileAccess` trait with its mock in the server crate (`files/mod.rs`) and the real implementation (`files/fs.rs`): absolute, canonical, regular file inside a root, size before reading, errors naming the allowed directories, listing of candidate files; integration tests with temporary directories for `..` traversal, an escaping symbolic link, a directory, a missing file and the size limit

## 2. Formats

- [x] 2.1 CSV parser (`files/csv.rs`): frame from the columns, case-insensitive trimmed headers, quoting, blank lines, finite numbers, errors with line numbers, each point located by its line; unit tests from strings
- [x] 2.2 GeoJSON parser (`files/geojson.rs`): FeatureCollection, Feature and bare geometry, Point and MultiPoint, errors with feature index and geometry type, each point located by its feature and, within a MultiPoint, its point; unit tests from strings
- [x] 2.3 Extension dispatch and the point-limit check shared by both parsers; unit tests for too many points, no points and an unsupported extension

## 3. Samples

- [x] 3.1 `samples/capitals.csv`, `samples/capitals-ecef.csv` (generated from the first with the service's conversion), `samples/landmarks.geojson` and `samples/grid-1000.csv`; an integration test parses each and checks its frame and point count

## 4. Following a job

- [x] 4.1 Job watcher (`batch/watcher.rs`): submit, subscribe, initial `get_job`, progress from events, polling while the feed is down and after `Reset`, cancellation cancelling the job, any other exit that stops following an unfinished job cancelling it too, progress reports racing the cancellation; unit tests against mocked `LocationService` and `EventFeed`
- [x] 4.2 Job to task mapping (`batch/task.rs`): status table, status messages, error results for failed jobs, unknown ids as `-32602`; unit tests for every job status
- [x] 4.3 Result builder (`batch/result.rs`): structured content, points only up to 100, the two `resource_link` items, the text summary; unit tests

## 5. Tools and tasks in the handler

- [x] 5.1 `convert_points` and `convert_file` routes with their schemas and the umbrella's annotations, the ENU origin check before any file or job, the `from` check for files; unit tests against mocked `LocationService` and `FileAccess`
- [x] 5.2 Tasks in `LocationMcpServer`: `enable_tasks()`, a task answer only to a 2026-07-28 request whose client declares the extension, `get_task`, `cancel_task`, `update_task`; the synchronous path with progress notifications otherwise; the composition root wires `FileAccess`, the watcher and the settings
- [x] 5.3 Integration tests over the in-process transport in both eras: the task flow (create, get while working, completed with result, failed job, cancel, unknown id), the synchronous flow with progress on 2025-11-25 and on 2026-07-28 without the extension, cancellation of a call cancelling the job, a rejected point of a file named by its place in the file
- [x] 5.4 HTTP-level test: a synchronous call over Streamable HTTP whose response stream carries progress before the result
- [x] 5.5 Update the insta snapshots of the tool listing and the server capabilities

## 6. Stack

- [x] 6.1 `compose.yaml`: mount `./samples` read-only at `/workspace/samples` and set the MCP container's working directory to `/workspace`; verify that `samples/capitals.csv` converts through the container and through the native binary started from the repository root
- [x] 6.2 `.mcp.json`: `"timeout": 600000` on the `location` server

## 7. Verification and documentation

- [x] 7.1 `docs/development.md`: batch conversions, the `[files]` and `[tasks]` settings, the samples, and watching a task in Claude Code with `/tasks`
- [x] 7.2 `scripts/test.sh` passes
