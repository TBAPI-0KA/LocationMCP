# mcp-runtime Specification

## Purpose
How the MCP server process is configured, which transports it serves and how they are protected, how it identifies itself to clients of both protocol eras, and how it reports health and stops. The MCP surface — tools, resources, prompts — belongs to its own capabilities.

## Requirements

### Requirement: Configuration from a file

The server SHALL read its configuration only from the TOML file named by the `--config` argument, SHALL reject unknown or missing keys with a non-zero exit status and a message naming them, and SHALL NOT take configuration from environment variables.

#### Scenario: Unknown key

- **WHEN** the configuration file contains a key the server does not define
- **THEN** the server exits with a non-zero status before serving, naming the key

#### Scenario: No configuration argument

- **WHEN** the server starts without `--config`
- **THEN** it exits with a non-zero status and a usage message

### Requirement: stdio transport

With `serve --transport stdio` the server SHALL speak MCP over stdin and stdout, SHALL write nothing but protocol messages to stdout, and SHALL write its logs to stderr.

#### Scenario: Clean protocol stream

- **WHEN** a client sends a request over stdin
- **THEN** every line on stdout is a JSON-RPC message, and log output appears only on stderr

### Requirement: Streamable HTTP transport

With `serve --transport http` the server SHALL serve Streamable HTTP at `/mcp` on the configured address: statelessly for 2026-07-28 requests, and with an `Mcp-Session-Id` session for clients that initialize with an earlier revision.

#### Scenario: Modern request

- **WHEN** a client POSTs a 2026-07-28 request with the required protocol headers and `_meta`
- **THEN** the server answers it without creating a session

#### Scenario: Legacy session

- **WHEN** a client POSTs an `initialize` request for 2025-11-25
- **THEN** the response carries an `Mcp-Session-Id` header, and later requests in that session succeed

### Requirement: Request limits

The HTTP transport SHALL answer 413 to a body above `max_body_bytes`, SHALL cut off a request whose headers or body take longer than `receive_timeout_ms` to arrive, and SHALL NOT time responses.

#### Scenario: Oversized body

- **WHEN** a client POSTs a body above the limit
- **THEN** the response is 413

#### Scenario: Stalled body

- **WHEN** a client stops sending a request body
- **THEN** the server answers 408 after the timeout and closes the connection

### Requirement: Host and Origin validation

The HTTP transport SHALL answer 403 to any request to `/mcp` whose `Host` is not in the configured host allowlist, or whose `Origin` header is present and not in the configured origin allowlist. A request without an `Origin` header SHALL pass the origin check.

#### Scenario: Foreign origin

- **WHEN** a request to `/mcp` carries `Origin: https://evil.example`
- **THEN** the response is 403

#### Scenario: Foreign host

- **WHEN** a request to `/mcp` carries a `Host` outside the allowlist
- **THEN** the response is 403

#### Scenario: Non-browser client

- **WHEN** a request to `/mcp` carries no `Origin` header and an allowed `Host`
- **THEN** the request is processed

### Requirement: Server identity for both eras

The server SHALL present the same name, `location-mcp`, and the same title, version and instructions to 2026-07-28 clients through `server/discover` and to clients of earlier revisions through the initialize handshake.

#### Scenario: Modern discovery

- **WHEN** a 2026-07-28 client calls `server/discover`
- **THEN** the result lists 2026-07-28 among the supported versions and carries the server's name, title, version and instructions

#### Scenario: Legacy handshake

- **WHEN** a client initializes with protocol version 2025-11-25
- **THEN** both sides agree on 2025-11-25, and the server reports the same name, title, version and instructions

### Requirement: Version reporting

The server SHALL report the commit recorded in the `VERSION` file next to its executable, and the version `dev` when that file does not exist.

#### Scenario: Development run

- **WHEN** no `VERSION` file exists next to the executable
- **THEN** the server reports version `dev`

#### Scenario: Packaged build

- **WHEN** a `VERSION` file exists next to the executable
- **THEN** the server reports the commit it records

### Requirement: Health check

The HTTP transport SHALL answer `GET /health` with 200 and the server version. The `healthcheck` subcommand SHALL exit with status 0 when that endpoint answers 200 at the configured address, and with a non-zero status otherwise.

#### Scenario: Healthy server

- **WHEN** `location-mcp healthcheck` runs while the HTTP transport is up
- **THEN** it exits with status 0

#### Scenario: Server down

- **WHEN** `location-mcp healthcheck` runs and nothing listens at the configured address
- **THEN** it exits with a non-zero status

### Requirement: Graceful shutdown

On Ctrl-C or SIGTERM the server SHALL stop accepting connections, close open streams and sessions within the configured grace period, and exit with status 0.

#### Scenario: Shutdown with an open stream

- **WHEN** shutdown is requested while a client holds an open response stream
- **THEN** the stream is closed and the process exits with status 0 within the grace period
