## ADDED Requirements

### Requirement: Service configuration

The server SHALL read the location service's `url` and `request_timeout_ms` from the `[service]` section of its configuration and SHALL reject a configuration without that section or with an invalid URL. The shipped configurations SHALL point at `http://127.0.0.1:43260` for the host and `http://location-service:43260` for the Compose stack.

#### Scenario: Missing section

- **WHEN** the configuration file has no `[service]` section
- **THEN** the server exits with a non-zero status before serving, naming `service`

#### Scenario: Invalid URL

- **WHEN** `url` is not an HTTP URL
- **THEN** the server exits with a non-zero status before serving, naming `url`

### Requirement: Location service connection

The server SHALL start and serve MCP requests whether or not the location service answers. While the service is unreachable, tool calls SHALL answer with a fixed unavailability message, and the server SHALL use the service once it answers.

#### Scenario: Service down at startup

- **WHEN** the server starts while nothing listens at the service URL
- **THEN** it serves `server/discover` and `tools/list` normally
- **AND** a tool call answers with an `isError` result saying that the service is unavailable

#### Scenario: Service comes up

- **WHEN** the service starts after the server
- **THEN** the next tool call succeeds without restarting the server

### Requirement: Discovery caching

For 2026-07-28 clients, the result of `server/discover` SHALL carry `ttlMs` 300000 and `cacheScope` `public`.

#### Scenario: Cache hints

- **WHEN** a 2026-07-28 client calls `server/discover`
- **THEN** the result carries `ttlMs` 300000 and `cacheScope` `public`
