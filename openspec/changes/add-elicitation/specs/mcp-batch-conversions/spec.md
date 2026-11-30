## MODIFIED Requirements

### Requirement: ENU origin for batches

`convert_points` and `convert_file` SHALL require `origin`, an LLH point, when `from` or `to` is `enu`. A call without it SHALL ask the client for the origin as the `mcp-elicitation` requirements describe, before reading any file or creating any job, and continue with the answer; a task SHALL be created only after the answer is in. It SHALL answer with an `isError` result naming `origin`, before reading any file or creating any job, when the client does not support elicitation or the user declines, cancels or answers with an invalid point.

#### Scenario: Origin given

- **WHEN** a client calls `convert_points` with `from` `llh`, `to` `enu` and an `origin`
- **THEN** a job is created without a question, and the converted points are ENU coordinates relative to that origin

#### Scenario: ENU target without origin

- **WHEN** a client without elicitation calls `convert_points` with `to` `enu` and no `origin`
- **THEN** the result is an `isError` result naming `origin`, and no job is created

#### Scenario: ENU file without origin

- **WHEN** a client without elicitation calls `convert_file` for a CSV file with `east`, `north` and `up` columns, `to` `llh` and no `origin`
- **THEN** the result is an `isError` result naming `origin`, the file has not been read and no job exists

#### Scenario: Origin missing, user answers

- **WHEN** a client that supports elicitation calls `convert_points` to `enu` without `origin`, and the user supplies an origin
- **THEN** the job runs with that origin

#### Scenario: Origin missing, user declines

- **WHEN** the user declines or cancels the question for the origin
- **THEN** the result is an `isError` result naming `origin`, the file has not been read and no job exists

#### Scenario: Task only after the answer

- **WHEN** a 2026-07-28 client that supports the Tasks extension calls `convert_points` to `enu` without `origin`
- **THEN** the first response is an input-required result and creates no task; a task is created when the retry carries the answer
