## ADDED Requirements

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

The service SHALL close a connection that stays idle after a request for longer than the configured `idle_timeout_ms`, and SHALL accept as that value only a whole number of seconds from 1 to 255, expressed in milliseconds.

#### Scenario: Idle connection

- **WHEN** a client sends a request, then keeps the connection open without sending anything for longer than the idle timeout
- **THEN** the service closes the connection

#### Scenario: Invalid timeout

- **WHEN** `idle_timeout_ms` is 1500 or 300000
- **THEN** the service exits with a non-zero status before listening, naming `http.idle_timeout_ms`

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
