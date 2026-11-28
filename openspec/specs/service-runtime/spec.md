# service-runtime Specification

## Purpose
How the location service process is configured, starts, reports its health and version, answers errors and stops. Domain endpoints belong to their own capabilities.

## Requirements

### Requirement: Configuration from a file

The service SHALL read its configuration only from the TOML file named by the `--config` argument, SHALL validate the whole file before it starts listening, and SHALL exit with a non-zero status and a message naming every invalid or unknown key when validation fails. It SHALL NOT take configuration from environment variables or `.env` files.

#### Scenario: Valid configuration

- **WHEN** the service starts with `--config` pointing to a valid file
- **THEN** it listens on the configured host and port

#### Scenario: Invalid configuration

- **WHEN** the file lacks a required key or contains an unknown one
- **THEN** the service exits with a non-zero status before listening, naming the offending keys

#### Scenario: No configuration argument

- **WHEN** the service starts without `--config`
- **THEN** it exits with a non-zero status and a usage message

#### Scenario: Environment ignored

- **WHEN** a `.env` file in the working directory sets a key that the configuration file also sets
- **THEN** the service uses the value from the configuration file

### Requirement: Liveness and readiness

The service SHALL answer `GET /health` with 200, status `ok` and its version while the process runs, and `GET /health/ready` with 200 when the database answers a query within the configured timeout, or with 503 problem details when it does not.

#### Scenario: Live process

- **WHEN** a client requests `GET /health`
- **THEN** the response is 200 with status `ok` and the service version

#### Scenario: Database reachable

- **WHEN** a client requests `GET /health/ready` and the database answers
- **THEN** the response is 200

#### Scenario: Database unreachable

- **WHEN** a client requests `GET /health/ready` and the database does not answer within the timeout
- **THEN** the response is 503 with an `application/problem+json` body

### Requirement: Version reporting

The service SHALL report the commit and build time recorded in the `VERSION` file next to its entry point, and the version `dev` when that file does not exist.

#### Scenario: Packaged build

- **WHEN** the `VERSION` file exists
- **THEN** `GET /health` reports the commit it records

#### Scenario: Development run

- **WHEN** the `VERSION` file does not exist
- **THEN** `GET /health` reports `dev`

### Requirement: Problem details

The service SHALL answer every error with an RFC 9457 `application/problem+json` body carrying `type`, `title` and `status`, and SHALL NOT expose stack traces or internal error messages to the client.

#### Scenario: Unknown route

- **WHEN** a client requests a path the service does not serve
- **THEN** the response is 404 with problem details

#### Scenario: Unexpected failure

- **WHEN** a handler throws an unexpected error
- **THEN** the response is 500 with problem details that omit the error's message and stack, and the error is logged

### Requirement: Request logging

The service SHALL write structured JSON log lines at the configured level, one per completed request, recording method, path, status and duration in milliseconds.

#### Scenario: Request logged

- **WHEN** a request completes
- **THEN** one log line records its method, path, status and duration

### Requirement: Graceful shutdown

When shutdown is requested by SIGINT or SIGTERM, the service SHALL stop accepting connections, let in-flight requests finish within the configured grace period, close the database connection and exit with status 0.

#### Scenario: Shutdown with a request in flight

- **WHEN** shutdown is requested while a request is being handled
- **THEN** that request completes, the database connection closes and the process exits with status 0
