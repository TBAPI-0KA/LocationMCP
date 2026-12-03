## ADDED Requirements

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
