## ADDED Requirements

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
