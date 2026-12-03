## Context

The umbrella (`demo-host-and-docs`) fixes the four targets, the client the tests talk through, and the split between these tests and the Bash checks of the stack. The end-to-end group raises the stack with `scripts/up.sh` and builds `deploy/` with `scripts/build.sh`, so both servers are the ones the current tree builds, and the packaged server calls the stack's service on 127.0.0.1:43260.

## Decisions

### The target

- `mcp/crates/location-demo/tests/e2e/main.rs`, declared in `Cargo.toml` with `test = false`. A plain `cargo test`, and the unit and integration groups, leave it out; `cargo test -p location-demo --test e2e` runs it. Clippy's `--all-targets` leaves it out too, so the static group lints it by name.
- The targets come from `config/location-demo.local.toml`, loaded with the demo host's own configuration code: the stack's URL, and the packaged server with its configuration. The stdio server starts in the repository root, as it does for a host started there, so `samples/capitals.csv` resolves.
- The tests talk through `RmcpConnection` and `DemoClient`, as the binary does, with a scripted `User` from the test tree. It answers from a queue and records each question it was asked. A `Terminal` from the test tree records what the host prints, so progress, log messages and notifications can be awaited.
- A macro writes one test per scenario and target, named like `batches::stdio_2025_11_25`, so a failure names the transport and the revision. Scenarios that concern one era or one transport exist only for those targets.

### Scenarios

| Module | Checks |
|---|---|
| `connection` | The server's name `location-mcp` and the version in `deploy/VERSION`, the negotiated revision, and the capabilities and extensions of each era |
| `tools` | The listing: 11 tools on 2026-07-28, and `describe_place` as well on 2025-11-25 with sampling declared; results of `convert_coordinates`, `measure_distance`, `find_destination` and `measure_area`; an invalid argument answered as an `isError` result naming it |
| `places` | `create_place`, `list_places` until the place appears, `find_nearby_places`, `update_place`; `delete_place` confirmed through the scripted user, then a read of the place answered as an unknown resource |
| `questions` | `convert_coordinates` to `enu` without an origin: the answer gives east, north and up; a decline gives an error naming `origin` |
| `resources` | A created place listed and read; the three templates; its id completed from the start of its name |
| `prompts` | The three prompts; `explore-place` with a created place embedded; `to` and `path` completed |
| `batches` | `samples/capitals.csv` to `ecef`: on 2026-07-28 a task followed to `completed` through its status messages, on 2025-11-25 progress notifications counting the converted points of 40; then the 40 points read from `location://jobs/{id}/result`. The server sends no progress for the completion itself, so the last notification may count fewer than 40 |
| `cancellation` | `samples/grid-1000.csv` cancelled after its first status message or progress notification: on 2026-07-28 the task ends `cancelled`; on 2025-11-25, at log level `info`, the server's message says the job was cancelled with its call |
| `files` | `compose.yaml` refused as outside the allowed directories, with no roots declared |
| `changes` | A list change after a place is created, and an update of the followed place after `update_place` |
| `map_view` | `ui://location-mcp/map` read as one `text/html;profile=mcp-app` document; the place tools carry `_meta.ui.resourceUri` |
| `legacy` | 2025-11-25 only: a log message at `info` for a created place; `describe_place` answered by the scripted user stores the reply. Over stdio only: a CSV file in a temporary directory, declared as a root, converts; on 2026-07-28 the same call is refused |
| `binary` | `deploy/location-demo` with `deploy/location-demo.local.toml` over stdio, in both modes. A `call` given as one command prints its result and exits with status 0, and one that answers `isError` exits with status 1. An interactive session fed `tools`, a `call` and `quit` through a pipe prints the tool names and the result, and exits with status 0 |

`binary` runs over stdio with each revision; the packaged demo host is what a reader runs first.

### Data and timing

- The stack's database may hold a developer's data. The tests never assume it empty, and they never touch what they did not create. The places they create carry unique names, and each scenario deletes its places at its end.
- The tests wait on conditions — a notification, a status message, a log line — each with a deadline of 30 seconds, and never sleep. Notifications are filtered by the URIs a test created, since the tests run in parallel against one stack.
- A stdio server that has just started follows the service's event stream only once its first connection is up, and receives nothing of what changed before. Over stdio, a test that waits for a notification or for batch progress therefore repeats the change or the batch every second until it arrives, within the deadline. Over HTTP the container's stream is long connected, and the change is made once.
- The batches use the samples. `capitals.csv` takes under a second at the stack's 20 ms a point. `grid-1000.csv` takes about 20 seconds, but is cancelled after its first progress.

### The end-to-end group

`stack_e2e` takes this order:

1. The stack is brought down, and `up.sh` is checked to refuse a busy port.
2. The stack is raised, and checked from outside.
3. `scripts/build.sh` runs, and the deploy package is checked.
4. `cargo test -p location-demo --test e2e --locked` runs, as one check.
5. The volume is checked to survive a second `up.sh`, then the stack stops, the exit codes are checked, and the stack is purged or restored.

The packaged server needs the stack's service, so the MCP tests run while the stack is up and after the build. The five curl requests go: `stack_converts_a_sample`, `stack_refuses_a_file_outside_the_samples`, `stack_serves_the_map_view`, `stack_deploy_binary_answers_on_stdio` and `stack_deploy_binary_serves_the_map_view`, with their helpers. The scenarios `batches`, `files`, `map_view` and `connection` check the same things through MCP, over both transports.

### Tests of the tests

None beyond running them. Each scenario is checked once to fail when what it asserts is broken, for example by pointing it at a wrong sample file, before it is committed.
