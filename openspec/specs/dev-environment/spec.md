# dev-environment Specification

## Purpose
The developer environment: how tests run, which infrastructure they use, and what every script guarantees on Linux, macOS and Windows with Git Bash.

## Requirements

### Requirement: Single test entry point

`scripts/test.sh` SHALL run the static checks, unit tests, integration tests and end-to-end tests of every workspace, SHALL exit with a non-zero status when any of them fails, and SHALL accept `--static`, `--unit`, `--integration` and `--e2e` to run only the selected groups. The end-to-end group SHALL raise the Compose stack, check it from outside, and leave the stack as it found it.

#### Scenario: Full run

- **WHEN** a developer runs `scripts/test.sh` without flags
- **THEN** every group runs for every workspace, and the exit status is 0 only if all of them pass

#### Scenario: Selected group

- **WHEN** a developer runs `scripts/test.sh --unit`
- **THEN** only the unit tests run

#### Scenario: End-to-end group on a stopped stack

- **WHEN** a developer runs `scripts/test.sh --e2e` while the stack is down
- **THEN** the stack is raised with `scripts/up.sh`, checked, and stopped again

### Requirement: TypeScript static checks

For the Bun workspace, the static group SHALL check formatting with Biome, lint with ESLint and type-check with `tsc`, and SHALL fail on any finding.

#### Scenario: Unannotated declaration

- **WHEN** a source file declares a variable or a parameter without a type annotation
- **THEN** the static group fails and names the file and line

### Requirement: Test database

Integration tests SHALL run against PostgreSQL from the project's `compose.yaml`, in a dedicated `location_test` database. `scripts/test.sh` SHALL start that database when it is not running and stop it again afterwards, and SHALL leave a database it found running untouched.

#### Scenario: Database down

- **WHEN** integration tests are selected and the Compose database is not running
- **THEN** the script starts it, waits until it is healthy, runs the tests and stops it

#### Scenario: Database up

- **WHEN** integration tests are selected and the Compose database is already running
- **THEN** the script runs the tests against it and leaves it running

### Requirement: Portable scripts

Every script in `scripts/` SHALL run unchanged under Bash on Linux and macOS and under Git Bash on Windows, and SHALL fail fast with a message naming the missing prerequisite when a required tool is absent or the Docker daemon is not running.

#### Scenario: Docker not running

- **WHEN** a script needs Docker and the daemon is not running
- **THEN** it exits with a non-zero status and says that Docker is not running

### Requirement: Rust static checks

For the Cargo workspace, the static group of `scripts/test.sh` SHALL check formatting with rustfmt and lint every target with Clippy, warnings denied, and SHALL fail on any finding.

#### Scenario: Clippy warning

- **WHEN** a crate triggers a Clippy warning
- **THEN** the static group fails and names the file and line

### Requirement: One command raises the stack

`scripts/up.sh` SHALL build the images and start PostgreSQL, the location service and the MCP server with Docker Compose, SHALL return only after every service reports healthy, and SHALL print the location service and MCP endpoints. Running it again SHALL keep the database volume and its contents.

#### Scenario: First start

- **WHEN** a developer runs `scripts/up.sh` on a machine where Docker is the only prerequisite installed
- **THEN** the script exits with status 0 once all three services are healthy, printing `http://127.0.0.1:43260` and `http://127.0.0.1:43261/mcp`

#### Scenario: Second start

- **WHEN** `scripts/up.sh` runs while the stack is up
- **THEN** the database volume and its contents remain

### Requirement: Stopping the stack

`scripts/down.sh` SHALL stop and remove the project's containers and network, and with `--purge` SHALL also remove the database volume.

#### Scenario: Purge

- **WHEN** a developer runs `scripts/down.sh --purge`
- **THEN** no container, network or volume of the project remains

### Requirement: Port pre-flight

Before building anything, `scripts/up.sh` SHALL verify that ports 43260–43262 on 127.0.0.1 are free or held by the project's own containers, and SHALL otherwise exit with a non-zero status naming the busy port. On Windows, a port inside an excluded port range SHALL count as busy.

#### Scenario: Port taken

- **WHEN** another process listens on 127.0.0.1:43261
- **THEN** `scripts/up.sh` exits with a non-zero status naming port 43261, before building

### Requirement: Localhost-only exposure

The Compose stack SHALL publish its ports on 127.0.0.1 only, and its application containers SHALL run as non-root users.

#### Scenario: Published ports

- **WHEN** the stack is running
- **THEN** every published port is bound to 127.0.0.1, and neither application container runs as root

### Requirement: Version stamping

Every image and the `deploy/` package SHALL carry a `VERSION` file recording the commit (`git describe --always --dirty`) and the UTC build time, and both apps SHALL report that commit.

#### Scenario: Uncommitted changes

- **WHEN** the stack is built from a working tree with uncommitted changes
- **THEN** both apps report a version ending in `-dirty`

### Requirement: Clean container stop

Both application containers SHALL exit with status 0 when Docker stops them.

#### Scenario: Stack stopped

- **WHEN** `docker compose stop` runs against the healthy stack
- **THEN** the location service and the MCP server containers exit with status 0

### Requirement: Deploy package

`scripts/build.sh` SHALL build the MCP server and the demo host natively in release mode into `artifacts/` and assemble `deploy/` from both binaries, their local configurations and `VERSION`, and SHALL fail if a source file, a debug symbol file (`.pdb`) or a source map would end up in `deploy/`.

#### Scenario: Clean package

- **WHEN** `scripts/build.sh` completes
- **THEN** `deploy/` holds the two binaries, their configurations and `VERSION`, and no `.pdb`, `.map`, `.rs` or `.ts` file

#### Scenario: Packaged demo host

- **WHEN** `deploy/location-demo --config deploy/location-demo.local.toml --transport stdio` runs from the repository root while the stack's service is up
- **THEN** it starts `deploy/location-mcp` and connects to it

### Requirement: MCP integration service instance

The MCP integration group of `scripts/test.sh` SHALL run against a location service instance on 127.0.0.1:43263 that uses the `location_test` database, SHALL start that instance and the test database when they are not running, SHALL wait until the instance reports ready or fail within a deadline, and SHALL stop the instance when the group ends, whatever its outcome.

#### Scenario: Group run

- **WHEN** a developer runs `scripts/test.sh --integration`
- **THEN** the Cargo integration tests find a ready service at 127.0.0.1:43263
- **AND** no service process remains afterwards

#### Scenario: Failing tests

- **WHEN** a Cargo integration test fails
- **THEN** the service instance is stopped, and the group fails

#### Scenario: Service does not start

- **WHEN** the instance does not report ready within the deadline
- **THEN** the group fails with the service's output, without running the Cargo tests

### Requirement: Claude Code project configuration

The repository SHALL carry a `.mcp.json` that declares the server `location` over Streamable HTTP at `http://127.0.0.1:43261/mcp`, and the server `location-stdio` that launches the packaged binary in `deploy/` over stdio with `deploy/location-mcp.local.toml`, so that Claude Code started from the repository root offers both servers for approval.

#### Scenario: HTTP server

- **WHEN** the stack is up and Claude Code starts in the repository root
- **THEN** `/mcp` lists `location`, and after approval its nine tools are available

#### Scenario: stdio server

- **WHEN** `scripts/build.sh` has built `deploy/` and the stack's service is up
- **THEN** `/mcp` lists `location-stdio`, and after approval its tools answer

#### Scenario: Legacy era

- **WHEN** Claude Code starts with `MCP_PROTOCOL_NEGOTIATION=legacy`
- **THEN** both servers connect with protocol revision 2025-11-25 and the tools return the same results

### Requirement: Samples in the container

The Compose stack SHALL mount the repository's `samples/` directory read-only into the MCP container at `/workspace/samples` and SHALL start the container with `/workspace` as its working directory, so that a relative path such as `samples/capitals.csv` names the same file for the container and for the native binary started from the repository root. The container SHALL NOT see host directories other than the mounted samples.

#### Scenario: Same relative path

- **WHEN** `convert_file` is called with `samples/capitals.csv` against the Compose stack, and against the native binary started from the repository root
- **THEN** both read the same file and return the same points

#### Scenario: Read-only mount

- **WHEN** a process in the MCP container tries to write below `/workspace/samples`
- **THEN** the write fails

#### Scenario: Host path outside the samples

- **WHEN** `convert_file` against the Compose stack names a file that exists on the host outside `samples/`
- **THEN** the result is an error

### Requirement: Claude Code HTTP timeout

The `location` server in `.mcp.json` SHALL set `timeout` to 600000 milliseconds, so that Claude Code does not end a long synchronous batch conversion at its default limit of 60 seconds.

#### Scenario: Timeout configured

- **WHEN** `.mcp.json` is read
- **THEN** its `location` server, the Streamable HTTP one, has `"timeout": 600000`

### Requirement: Map view build

Bun SHALL build the map view from `service/apps/map-view` into one HTML document, `artifacts/map-view/map.html`, which the MCP server embeds when it is compiled. `scripts/build.sh`, the Cargo steps of `scripts/test.sh` and the MCP image SHALL build the view before they compile the server, and the two scripts SHALL fail, naming Bun, where it is missing.

#### Scenario: Fresh clone

- **WHEN** `scripts/build.sh` runs in a clone that has no `artifacts/`
- **THEN** it builds the view, then the server, and the binary in `deploy/` serves the view

#### Scenario: Changed view

- **WHEN** a source file of the view changes and `scripts/test.sh --integration` runs
- **THEN** the server under test serves the view built from the changed source

#### Scenario: Image

- **WHEN** `scripts/up.sh` builds the MCP image
- **THEN** the server in the image serves the view

#### Scenario: Bun missing

- **WHEN** `scripts/build.sh` runs where Bun is not installed
- **THEN** it fails before compiling, naming Bun

### Requirement: MCP end-to-end targets

The end-to-end group SHALL drive the MCP server through the demo host's client against four targets: the stack's container over Streamable HTTP and the packaged binary over stdio, each with protocol revisions 2026-07-28 and 2025-11-25, all against the stack's service and database. It SHALL run them after it has raised the stack and built `deploy/`, and a failure SHALL name the scenario, the transport and the revision.

#### Scenario: Full run

- **WHEN** `scripts/test.sh --e2e` runs
- **THEN** the MCP end-to-end tests run against all four targets, after the stack is raised and `deploy/` is built, and the group fails if any of them fails

#### Scenario: Failure names the target

- **WHEN** a scenario fails over stdio with 2025-11-25 only
- **THEN** the name of the failing test names the scenario, stdio and 2025-11-25

### Requirement: MCP end-to-end coverage

For every target the MCP end-to-end tests SHALL check the server's identity and version, tool results and errors, the questions for an ENU origin and a deletion, resources and completion, prompts, a batch conversion with its task or progress, the cancellation of a batch, change notifications and the map view's resource. With 2025-11-25 they SHALL also check log messages and sampling, and over stdio roots. They SHALL also run the packaged demo host on a script of commands.

#### Scenario: Batch on each target

- **WHEN** the tests convert `samples/capitals.csv` on each target
- **THEN** a 2026-07-28 target answers with a task that completes, a 2025-11-25 target sends progress counting the converted points of 40, and every target's result holds 40 points

#### Scenario: Packaged demo host

- **WHEN** the tests run `deploy/location-demo` over stdio with a `call` as its one command, and again with `tools`, a `call` and `quit` piped into an interactive session
- **THEN** each run prints the result, the session also the tool names, and both exit with status 0

### Requirement: MCP end-to-end data

The MCP end-to-end tests SHALL delete the places they create, and SHALL leave every record they did not create as they found it.

#### Scenario: Existing data

- **WHEN** the stack's database holds places before the run
- **THEN** they are unchanged afterwards, and no place the tests created remains
