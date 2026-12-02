# mcp-elicitation Specification

## Purpose
How the MCP server asks the user for what a call lacks: the ENU origin of a conversion and the confirmation of a deletion. Both flows use form-mode elicitation. 2026-07-28 clients are asked through a multi-round-trip request with sealed state, earlier revisions through a request during the call, and clients without elicitation get a documented fallback.

## Requirements

### Requirement: Question forms

The server SHALL ask only with form-mode elicitation, SHALL NOT use URL mode, and SHALL ask only a client that declares `elicitation` with form mode (`{}` or `form`). The ENU origin form SHALL have `latitude` (number, -90 to 90, required), `longitude` (number, -180 to 180, required) and `height` (number, default 0), and a message saying why the origin is needed. The deletion form SHALL have one boolean, `confirm`, default false, and a message naming the place and its coordinates.

#### Scenario: Origin form

- **WHEN** a client that declares form elicitation is asked for an ENU origin
- **THEN** the request is a form with required `latitude` and `longitude`, `height` defaulting to 0, and a message

#### Scenario: Deletion form

- **WHEN** a client that declares form elicitation is asked to confirm a deletion
- **THEN** the request is a form with a boolean `confirm` defaulting to false, and a message naming the place and its coordinates

#### Scenario: URL-only client

- **WHEN** a client declares only URL elicitation
- **THEN** the server treats it as a client without elicitation

### Requirement: Question for a missing ENU origin

`convert_coordinates`, `convert_points` and `convert_file`, called with `from` or `to` `enu` and no `origin`, SHALL ask the client for the origin. When the user accepts, the conversion SHALL continue with the answered origin. When the user declines or cancels, or accepts with content that is not a valid LLH point, the call SHALL end with an `isError` result naming `origin`.

#### Scenario: Origin supplied by the user

- **WHEN** a client that supports elicitation calls `convert_coordinates` from `llh` to `enu` without `origin`, and the user accepts the form with an origin
- **THEN** the conversion is computed relative to that origin

#### Scenario: Origin declined

- **WHEN** the user declines or cancels the origin form
- **THEN** the call ends with an `isError` result naming `origin`, and the service has not been called

#### Scenario: Out-of-range answer

- **WHEN** the user accepts the form with a latitude of 120
- **THEN** the call ends with an `isError` result naming `origin`

#### Scenario: Origin given in the call

- **WHEN** a call carries `origin`
- **THEN** the client is not asked

### Requirement: Order of a batch's question

`convert_points` and `convert_file` SHALL ask for a missing ENU origin before creating any job, and before reading the file when the call names `enu` in `from` or `to`, else right after parsing it; a task SHALL be created only after the answer is in.

#### Scenario: Batch asks before any file is read

- **WHEN** a client calls `convert_file` to `enu` without `origin`
- **THEN** the question is sent before the file is read, and no job exists until the origin is answered

#### Scenario: Task after the answer

- **WHEN** a 2026-07-28 client that supports the Tasks extension calls `convert_points` to `enu` without `origin`, and then retries with the answer
- **THEN** the first response is an input-required result, and a task is created only for the retry

### Requirement: Confirmation of a deletion

`delete_place` SHALL ask the client to confirm before deleting, after reading the place. When the user accepts with `confirm` true, it SHALL delete the place and return it with `deleted` true. For any other answer (decline, cancel, or `confirm` false) it SHALL delete nothing and answer a result that is not an error, whose structured content has `deleted` false and the place as it is. An unknown `id` SHALL end with an `isError` result naming it, without a question.

#### Scenario: Confirmed

- **WHEN** the user accepts the deletion form with `confirm` true
- **THEN** the place is deleted and the result carries it with `deleted` true

#### Scenario: Not confirmed

- **WHEN** the user declines, cancels, or accepts with `confirm` false
- **THEN** the result is not an error, `deleted` is false, the place is returned unchanged, and a later read of the place still succeeds

#### Scenario: Unknown place

- **WHEN** `delete_place` is called with an id that no place has
- **THEN** the result is an `isError` result naming the id, and no question is sent

### Requirement: Clients without elicitation

For a client that does not declare form elicitation, in either era, a call with `from` or `to` `enu` and no `origin` SHALL end with an `isError` result naming `origin`, and `delete_place` SHALL delete without a question.

#### Scenario: No elicitation, origin missing

- **WHEN** a client without elicitation calls `convert_coordinates` to `enu` without `origin`
- **THEN** the result is an `isError` result naming `origin`, and no request is sent to the client

#### Scenario: No elicitation, deletion

- **WHEN** a client without elicitation calls `delete_place` with a known id
- **THEN** the place is deleted and returned with `deleted` true

### Requirement: Multi-round-trip questions on 2026-07-28

For a client that negotiated 2026-07-28 and declares form elicitation, the server SHALL ask by answering the call with an `input_required` result that carries one `elicitation/create` request and a sealed `requestState`, and SHALL read the answer from the `inputResponses` of the retry. It SHALL NOT send a server-initiated request to such a client.

#### Scenario: First round

- **WHEN** a 2026-07-28 client calls `convert_coordinates` to `enu` without `origin`
- **THEN** the result has `resultType` `input_required`, one elicitation request and a non-empty `requestState`

#### Scenario: Accepted retry

- **WHEN** the client retries the same call with the echoed `requestState` and an accepted origin in `inputResponses`
- **THEN** the result is the conversion

#### Scenario: Declined retry

- **WHEN** the client retries with a response whose action is `decline`
- **THEN** the call ends with an `isError` result naming `origin`

#### Scenario: Missing response

- **WHEN** the client retries with a valid `requestState` but no response for the question
- **THEN** the result is a new `input_required` result

### Requirement: Questions during the call on earlier revisions

For a client that negotiated an earlier revision and declares form elicitation, the server SHALL ask with an `elicitation/create` request sent during the call, and SHALL continue or end the call according to the answer. It SHALL NOT answer such a client with an `input_required` result.

#### Scenario: Accepted during the call

- **WHEN** a 2025-11-25 client that declares elicitation calls `convert_coordinates` to `enu` without `origin` and answers the request with an origin
- **THEN** the call's result is the conversion

#### Scenario: Canceled during the call

- **WHEN** the client answers with the action `cancel`
- **THEN** the call ends with an `isError` result naming `origin`

### Requirement: Sealed request state

The server SHALL seal `requestState` with HMAC-SHA256, bind it to the flow, the tool name and a digest of the call's arguments, and accept it for 10 minutes. A retry whose state is missing, altered, expired, of another flow, or bound to another tool or other arguments SHALL be answered with a fresh `input_required` result, not with an error, and its `inputResponses` SHALL NOT be used.

#### Scenario: Tampered state

- **WHEN** a retry carries a `requestState` with one character changed
- **THEN** the result is a new `input_required` result with a different state

#### Scenario: Other arguments

- **WHEN** a retry carries a valid `requestState` with arguments that differ from the first call's
- **THEN** the result is a new `input_required` result

#### Scenario: Other tool

- **WHEN** a valid `requestState` of `convert_coordinates` is sent with a call to `convert_points`
- **THEN** the result is a new `input_required` result

#### Scenario: Expired state

- **WHEN** a retry arrives more than 10 minutes after the state was sealed
- **THEN** the result is a new `input_required` result

#### Scenario: Missing state

- **WHEN** a retry carries `inputResponses` but no `requestState`
- **THEN** the result is a new `input_required` result

### Requirement: Request state key

The server SHALL take the sealing key from the optional `[request_state]` section's `key`, a base64 value of at least 32 bytes, and SHALL generate 32 random bytes at startup when the section is absent. It SHALL stop at startup, naming `key`, when the configured key is not valid base64 or is shorter than 32 bytes.

#### Scenario: Configured key across processes

- **WHEN** two server processes share a configured key and a state sealed by one is retried at the other
- **THEN** the retry is accepted

#### Scenario: Generated key

- **WHEN** a state sealed by one process without a configured key is retried at another
- **THEN** the retry is answered with a fresh `input_required` result

#### Scenario: Short key

- **WHEN** the configured key decodes to fewer than 32 bytes
- **THEN** the server exits with a non-zero status, naming `key`
