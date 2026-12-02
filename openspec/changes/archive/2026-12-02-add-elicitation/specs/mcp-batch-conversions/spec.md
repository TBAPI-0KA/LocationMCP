## MODIFIED Requirements

### Requirement: ENU origin for batches

`convert_points` and `convert_file` SHALL require `origin`, an LLH point, when either frame is `enu`, the file's included. A call without it SHALL ask as `mcp-elicitation` describes and go on with the answer, or answer with an `isError` result naming `origin` when the client lacks elicitation or the user declines, cancels or gives an invalid point; before any job or task exists, and before reading the file when the call names `enu`, else right after parsing it.

#### Scenario: Origin given

- **WHEN** a client calls `convert_points` with `from` `llh`, `to` `enu` and an `origin`
- **THEN** a job is created without a question, and the converted points are ENU coordinates relative to that origin

#### Scenario: ENU target without origin

- **WHEN** a client without elicitation calls `convert_points` with `to` `enu` and no `origin`
- **THEN** the result is an `isError` result naming `origin`, and no job is created

#### Scenario: ENU frame named without origin

- **WHEN** a client without elicitation calls `convert_file` with `from` `enu`, `to` `llh` and no `origin`
- **THEN** the result is an `isError` result naming `origin`, and the file is not read

#### Scenario: ENU file without origin

- **WHEN** a client without elicitation calls `convert_file` without `from` for a CSV file with `east`, `north` and `up` columns, `to` `llh` and no `origin`
- **THEN** the result is an `isError` result naming `origin`, and no job exists

#### Scenario: Origin missing, user answers

- **WHEN** a client that supports elicitation calls `convert_points` to `enu` without `origin`, and the user supplies an origin
- **THEN** the job runs with that origin

#### Scenario: Origin missing, user declines

- **WHEN** the user declines or cancels the question for the origin
- **THEN** the result is an `isError` result naming `origin`, and no job exists

#### Scenario: Task only after the answer

- **WHEN** a 2026-07-28 client that supports the Tasks extension calls `convert_points` to `enu` without `origin`
- **THEN** the first response is an input-required result and creates no task; a task is created when the retry carries the answer
