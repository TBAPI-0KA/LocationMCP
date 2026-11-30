## MODIFIED Requirements

### Requirement: ENU origin

`convert_coordinates` SHALL require `origin`, an LLH point, when `from` or `to` is `enu`. A call without it SHALL ask the client for the origin as the `mcp-elicitation` requirements describe, and continue with the answer. It SHALL answer with an `isError` result naming `origin`, without calling the service, when the client does not support elicitation or the user declines, cancels or answers with an invalid point.

#### Scenario: ENU target without an origin

- **WHEN** a client without elicitation converts an LLH point to `enu` without `origin`
- **THEN** the result has `isError` true and its text names `origin`
- **AND** the service receives no request

#### Scenario: ENU source without an origin

- **WHEN** a client without elicitation converts an ENU point to `llh` without `origin`
- **THEN** the result has `isError` true and its text names `origin`

#### Scenario: Origin missing, user answers

- **WHEN** a client that supports elicitation converts from `llh` to `enu` without `origin`, and the user supplies an origin
- **THEN** the result is the conversion relative to that origin

#### Scenario: Origin missing, user declines

- **WHEN** the user declines or cancels the question for the origin
- **THEN** the result has `isError` true and its text names `origin`, and the service has not been called

#### Scenario: ENU with an origin

- **WHEN** a client converts the ENU point 0, 0, 0 to LLH with an origin
- **THEN** the client is not asked, and the result is the origin

### Requirement: Delete a place

`delete_place` SHALL answer an object with `deleted` and `place`, and SHALL first ask the client to confirm, as the `mcp-elicitation` requirements describe. On confirmation it SHALL delete the place with the given `id` and answer `deleted` true with the place as it was; when the user does not confirm, it SHALL delete nothing and answer, in a result that is not an error, `deleted` false with the place as it is. A client without elicitation SHALL be answered as if it had confirmed, without a question. An unknown `id` SHALL be answered with an `isError` result naming it.

#### Scenario: Deleted

- **WHEN** the user confirms the deletion of an existing place
- **THEN** the result has `deleted` true and the place as it was, and the place can no longer be listed

#### Scenario: Not confirmed

- **WHEN** the user declines, cancels or answers `confirm` false
- **THEN** the result is not an error, `deleted` is false, and the place still exists

#### Scenario: Unknown id

- **WHEN** a client deletes an `id` that does not exist
- **THEN** the result has `isError` true and its text names the id

#### Scenario: Client without elicitation

- **WHEN** a client without elicitation deletes an existing place
- **THEN** the place is deleted without a question, and the result has `deleted` true and the place as it was
