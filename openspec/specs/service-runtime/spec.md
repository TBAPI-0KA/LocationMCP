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

### Requirement: Request body limit

The service SHALL answer a request whose body exceeds the configured `max_body_bytes` with 413 problem details, whether the body declares its length or arrives in chunks, and SHALL NOT pass such a body to a handler.

#### Scenario: Declared length too large

- **WHEN** a client posts a body whose `Content-Length` exceeds the limit
- **THEN** the response is 413 with an `application/problem+json` body

#### Scenario: Chunked body too large

- **WHEN** a client posts a chunked body without `Content-Length` that grows past the limit
- **THEN** the response is 413 with an `application/problem+json` body

#### Scenario: Body at the limit

- **WHEN** a client posts a valid request whose body is exactly the limit
- **THEN** the request is processed normally

### Requirement: Idle timeout

The service SHALL close a connection that stays idle after a request for longer than the configured `idle_timeout_ms`, and SHALL accept as that value only a whole number of seconds from 1 to 89, expressed in milliseconds: the event stream's heartbeat comes at half the idle timeout and has to come within the 45-second stall timeout of the MCP server's event feed.

#### Scenario: Idle connection

- **WHEN** a client sends a request, then keeps the connection open without sending anything for longer than the idle timeout
- **THEN** the service closes the connection

#### Scenario: Invalid timeout

- **WHEN** `idle_timeout_ms` is 1500 or 300000
- **THEN** the service exits with a non-zero status before listening, naming `http.idle_timeout_ms`

#### Scenario: Heartbeat beyond the stall timeout

- **WHEN** `idle_timeout_ms` is 90000
- **THEN** the service exits with a non-zero status before listening, naming `http.idle_timeout_ms` and the heartbeat as the reason

### Requirement: Validation errors

The service SHALL answer a request that fails validation with 400 problem details of type `/api/v1/problems/validation-error`, whose `errors` member lists every invalid field with a `detail` and either a `pointer`, a JSON Pointer into the body, or a `parameter`, the name of a path or query parameter.

#### Scenario: Several invalid fields

- **WHEN** a request body has an out-of-range `latitude` and lacks a required `longitude`
- **THEN** `errors` holds one entry at each of the two pointers

#### Scenario: Invalid parameter

- **WHEN** a query parameter fails validation
- **THEN** `errors` holds an entry whose `parameter` is that parameter's name

#### Scenario: Body not JSON

- **WHEN** an endpoint that takes JSON receives a body that does not parse
- **THEN** the response is 400 problem details of type `about:blank`

### Requirement: Schema migrations at startup

Before it starts listening, the service SHALL connect to the database and apply every pending migration, and SHALL exit with a non-zero status without listening when the database is unreachable or a migration fails.

#### Scenario: Empty database

- **WHEN** the service starts against a database without its tables
- **THEN** it creates them through the migrations and then listens

#### Scenario: Migrated database

- **WHEN** the service starts against a database that has every migration
- **THEN** it applies none and listens

#### Scenario: Database unreachable

- **WHEN** the service starts and the database does not answer
- **THEN** it exits with a non-zero status and never listens
