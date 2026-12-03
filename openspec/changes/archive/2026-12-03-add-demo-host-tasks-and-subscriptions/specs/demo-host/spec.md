## ADDED Requirements

### Requirement: Tasks on 2026-07-28

With 2026-07-28, when the server answers a tool call with a task, the host SHALL read the task with `tasks/get` at the task's `pollIntervalMs` until its status is terminal, and SHALL print each status message that differs from the previous one. When the task ends, the host SHALL print a completed task's result as it prints a tool result, a failed task's error, or that the task was cancelled.

#### Scenario: Batch as a task

- **WHEN** with 2026-07-28 the user converts `samples/grid-1000.csv` to `ecef`
- **THEN** the host prints the task's id, then status messages counting the converted points as they change, then the result with the job and its links

### Requirement: Cancelling a running command

Ctrl+C while a command runs SHALL cancel it, then return to the prompt in the interactive session or end a one command with status 130. A followed task SHALL be cancelled with `tasks/cancel` and followed until its status is terminal. Any other request SHALL be abandoned, which sends `notifications/cancelled` over stdio and over 2025-11-25 HTTP, and closes the response over 2026-07-28 HTTP. Ctrl+C at the prompt SHALL discard the line being typed and SHALL NOT end the session.

#### Scenario: Cancelled task

- **WHEN** with 2026-07-28 the user presses Ctrl+C while the conversion of `samples/grid-1000.csv` is followed
- **THEN** the host prints the task's status `cancelled` and returns to the prompt

#### Scenario: Cancelled call

- **WHEN** with 2025-11-25 the user presses Ctrl+C while the conversion of `samples/grid-1000.csv` runs
- **THEN** the host prints `cancelled` and returns to the prompt, and the server cancels the batch job

#### Scenario: Ctrl+C at the prompt

- **WHEN** the user presses Ctrl+C at the prompt
- **THEN** the line is discarded and the session goes on

### Requirement: Subscriptions

`subscribe <uri>` and `unsubscribe <uri>` SHALL start and stop following a resource: with 2026-07-28 through the host's listen stream, with 2025-11-25 with `resources/subscribe` and `resources/unsubscribe`. In both eras the host SHALL print each resource update and each list change as it arrives, also while the user types a command. As one command, `subscribe <uri>` SHALL print the changes until Ctrl+C and then exit with status 0.

#### Scenario: Update of a followed place

- **WHEN** the user subscribes to a place's URI and another client updates the place
- **THEN** the host prints the place's URI as changed

#### Scenario: List change

- **WHEN** another client creates a place
- **THEN** the host prints that the resource list changed, in either era and without a subscription

#### Scenario: Following as one command

- **WHEN** `location-demo ... subscribe location://places/<id>` runs, another client updates the place, and the user presses Ctrl+C
- **THEN** the host prints the place's URI as changed, then exits with status 0

### Requirement: Listen stream on 2026-07-28

With 2026-07-28 the host SHALL keep one `subscriptions/listen` stream with `resourcesListChanged` and the subscribed URIs. It SHALL open the stream at connection and replace it whenever the set changes, opening the new stream before cancelling the old one. When the server ends the stream, the host SHALL open it again with the same set.

#### Scenario: Set changed

- **WHEN** with 2026-07-28 the user subscribes to a second URI
- **THEN** the host opens a stream with both URIs before it cancels the stream with the first

#### Scenario: Stream ended by the server

- **WHEN** with 2026-07-28 the server ends the listen stream
- **THEN** the host prints that it listens again, and opens a stream with the same URIs

## MODIFIED Requirements

### Requirement: Declared capabilities

With 2026-07-28 the host SHALL declare form elicitation and the Tasks extension, `io.modelcontextprotocol/tasks`. With 2025-11-25 it SHALL declare form elicitation, sampling and roots. It SHALL NOT declare URL elicitation or the MCP Apps extension, nor, with 2026-07-28, sampling or roots. Its client information SHALL name it `location-demo`.

#### Scenario: 2026-07-28

- **WHEN** the host connects with 2026-07-28
- **THEN** its capabilities hold form elicitation and the Tasks extension, and neither sampling, roots nor `io.modelcontextprotocol/ui`

#### Scenario: 2025-11-25

- **WHEN** the host connects with 2025-11-25 and runs `tools`
- **THEN** the listing includes `describe_place`, which the server lists only to clients that declare sampling
