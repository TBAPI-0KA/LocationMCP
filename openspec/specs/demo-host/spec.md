# demo-host Specification

## Purpose
The terminal MCP host on the rmcp client: how it is started and configured, how it connects over each transport in each protocol era, the commands it runs once or in an interactive session, what it prints, how it answers the server's questions — forms, and on 2025-11-25 sampling and roots — and how it follows tasks, cancels a running command and follows resource changes.

## Requirements

### Requirement: Command line

`location-demo` SHALL require `--config` with the path of a TOML file and `--transport` with `stdio` or `http`. It SHALL accept `--protocol` with `2026-07-28`, the default, or `2025-11-25`, and after the options a command with its arguments. A missing or invalid option SHALL end it with a usage message before it connects.

#### Scenario: Missing configuration

- **WHEN** `location-demo --transport http` runs
- **THEN** it exits with a non-zero status and a usage message naming `--config`, without connecting

#### Scenario: Default revision

- **WHEN** `location-demo` runs without `--protocol`
- **THEN** it connects with protocol revision 2026-07-28

### Requirement: Configuration file

The configuration file SHALL give `[http] url`, an `http` URL of the server; `[stdio] binary` and `[stdio] config`, the server binary and its configuration file; and `[roots] directories`, the directories the host declares as roots. Relative paths SHALL resolve against the directory of the file, and a `binary` without an extension SHALL take the platform's executable suffix.

#### Scenario: Same file in config and deploy

- **WHEN** the host loads `config/location-demo.local.toml`, or its copy in `deploy/`
- **THEN** both name the server binary and the server configuration in `deploy/`, and the repository root as the root

### Requirement: Configuration errors

An unknown or missing key, an invalid value, or a root directory that does not exist SHALL stop the host before it connects, with a message naming the key or the directory.

#### Scenario: Unknown key

- **WHEN** the file holds a key the host does not know
- **THEN** the host exits with a non-zero status naming the key, without connecting

#### Scenario: Missing root

- **WHEN** a directory in `[roots] directories` does not exist
- **THEN** the host exits with a non-zero status naming the directory

### Requirement: Transports

Over `stdio` the host SHALL start the configured binary with `--config <config> serve --transport stdio` in the host's own working directory, and speak MCP over the binary's standard input and output. Over `http` it SHALL send its requests to the configured URL.

#### Scenario: Relative sample path over stdio

- **WHEN** the host runs over stdio from the repository root and the user converts `samples/capitals.csv`
- **THEN** the server reads the repository's sample file

### Requirement: Protocol revisions

With 2026-07-28 the host SHALL connect with `server/discover`, and with 2025-11-25 with the `initialize` handshake. `info` SHALL print the server's name and version, the negotiated revision, the transport, the server's capabilities and extensions, and its instructions.

#### Scenario: stdio with 2026-07-28

- **WHEN** the host runs `info` with `--transport stdio` from the repository root, `deploy/` built and the stack's service up
- **THEN** it starts the packaged server and prints `location-mcp` with the version in `deploy/VERSION` and revision 2026-07-28

#### Scenario: HTTP with 2025-11-25

- **WHEN** the host runs `info` with `--transport http --protocol 2025-11-25` while the stack is up
- **THEN** it prints revision 2025-11-25 and the server's `logging` capability

### Requirement: Connection failures

When the host cannot connect it SHALL exit with a non-zero status and the reason. Over stdio it SHALL also print the last lines the server wrote to its standard error, which it otherwise does not show.

#### Scenario: Server unreachable

- **WHEN** the host runs with `--transport http` while the stack is down
- **THEN** it exits with a non-zero status naming the URL

#### Scenario: Server fails to start

- **WHEN** the configured server configuration is invalid
- **THEN** the host exits with a non-zero status and prints the server's error output

### Requirement: Declared capabilities

With 2026-07-28 the host SHALL declare form elicitation and the Tasks extension, `io.modelcontextprotocol/tasks`. With 2025-11-25 it SHALL declare form elicitation, sampling and roots. It SHALL NOT declare URL elicitation or the MCP Apps extension, nor, with 2026-07-28, sampling or roots. Its client information SHALL name it `location-demo`.

#### Scenario: 2026-07-28

- **WHEN** the host connects with 2026-07-28
- **THEN** its capabilities hold form elicitation and the Tasks extension, and neither sampling, roots nor `io.modelcontextprotocol/ui`

#### Scenario: 2025-11-25

- **WHEN** the host connects with 2025-11-25 and runs `tools`
- **THEN** the listing includes `describe_place`, which the server lists only to clients that declare sampling

### Requirement: Commands

The host SHALL offer the commands `help`, `info`, `tools`, `call`, `resources`, `templates`, `read`, `prompts`, `prompt`, `complete`, `level` and `quit`. An unknown command, a malformed command, or tool arguments that are not a JSON object SHALL print the problem and send nothing. A protocol error SHALL print its code and message.

#### Scenario: Tool call

- **WHEN** the user runs `call measure_distance {"from":{"latitude":48.8584,"longitude":2.2945},"to":{"latitude":51.5007,"longitude":-0.1246}}`
- **THEN** the host prints the tool's result with the distance and the azimuths

#### Scenario: Invalid JSON

- **WHEN** the user runs `call measure_distance {"from":`
- **THEN** the host prints that the arguments are not valid JSON and sends nothing

#### Scenario: Unknown resource

- **WHEN** the user reads `location://places/00000000-0000-0000-0000-000000000000`
- **THEN** the host prints the error's code and message

### Requirement: Interactive session

Without a command after the options, the host SHALL print the server's name and version, the negotiated revision, the transport and the server's capabilities, then read one command per line until `quit` or the end of input. An error SHALL NOT end the session. Ending the session SHALL close the connection and stop a stdio server.

#### Scenario: Error in the session

- **WHEN** a command fails in the interactive session
- **THEN** the host prints the error and waits for the next command

#### Scenario: Commands from a pipe

- **WHEN** a file of commands is piped into the host
- **THEN** the host runs them in order and exits with status 0 at the end of the input

### Requirement: One command

With a command after the options, the host SHALL connect, run that command, print its output without the banner, close the connection and exit. The exit status SHALL be 0 when the command succeeded, and 1 after a usage error, a protocol error or an `isError` tool result.

#### Scenario: One call

- **WHEN** `location-demo --config deploy/location-demo.local.toml --transport stdio call measure_area '{"vertices":[{"latitude":0,"longitude":0},{"latitude":0,"longitude":1},{"latitude":1,"longitude":0}]}'` runs
- **THEN** it prints the area and the perimeter and exits with status 0

#### Scenario: Error result

- **WHEN** the one command is a tool call that answers with `isError`
- **THEN** the host prints the error and exits with status 1

### Requirement: Tool results

The host SHALL print a tool result's content blocks in order: text as it is, resource links with their URI and name, embedded resources with their URI and text. It SHALL mark an `isError` result as an error.

#### Scenario: Error result

- **WHEN** a tool answers with `isError`
- **THEN** the host prints its text marked as an error

#### Scenario: Links

- **WHEN** a batch conversion completes
- **THEN** the host prints the links to `location://jobs/{id}/result` and `location://jobs/{id}` after the result's text

### Requirement: Other output

The host SHALL print a resource's text contents, JSON pretty-printed, and a blob or an HTML document as its MIME type and size. It SHALL print a prompt's messages with their roles, with the URIs and text of embedded resources; completion values with their total and whether more exist; and listings with one item per line.

#### Scenario: Map view

- **WHEN** the user runs `read ui://location-mcp/map`
- **THEN** the host prints the MIME type `text/html;profile=mcp-app` and the document's size, not the document

#### Scenario: Completion

- **WHEN** the user runs `complete convert-file to e`
- **THEN** the host prints `ecef` and `enu`

### Requirement: Forms in the terminal

When the server asks with a form, the host SHALL show the form's message and ask whether to accept, decline or cancel. On accept it SHALL ask each field with its title, type, bounds, allowed values and default, and SHALL ask again for a value that does not fit. An empty line SHALL take the default or leave an optional field out. The end of input or Ctrl+C during a question SHALL cancel it.

#### Scenario: Value out of bounds

- **WHEN** the user answers 91 for the latitude
- **THEN** the host says the value exceeds 90 and asks for the latitude again

#### Scenario: Declined

- **WHEN** the user declines the origin question
- **THEN** the host prints the tool's error naming `origin`

### Requirement: Answers in each era

With 2026-07-28 the host SHALL answer an `input_required` result by sending the call again with the result's `requestState` and the answers in `inputResponses`, for at most 10 rounds. With 2025-11-25 it SHALL answer `elicitation/create` during the call.

#### Scenario: ENU origin with 2026-07-28

- **WHEN** the user converts an LLH point to `enu` without an origin, and accepts with latitude 48.8584 and longitude 2.2945
- **THEN** the host sends the call again with the state and the answer, and prints the point's east, north and up

#### Scenario: Deletion with 2025-11-25

- **WHEN** the user deletes a saved place and accepts with `confirm` true
- **THEN** the place is deleted and the host prints the result with `deleted` true

### Requirement: Sampling on 2025-11-25

With 2025-11-25 the host SHALL answer `sampling/createMessage` by showing the system prompt, the messages and the token limit and asking the user for the reply. A non-empty reply SHALL go back as the assistant's text message; an empty reply SHALL decline the request with an error.

#### Scenario: Description typed

- **WHEN** the user calls `describe_place` with a place's id and types a sentence as the reply
- **THEN** the host prints the place with that sentence as its description

#### Scenario: Declined

- **WHEN** the user answers the sampling request with an empty line
- **THEN** the tool answers with an error, and the place keeps its description

### Requirement: Roots on 2025-11-25

With 2025-11-25 the host SHALL answer `roots/list` with each configured directory as a `file://` root.

#### Scenario: File under a root

- **WHEN** over stdio the user converts a CSV file below the repository root and outside `samples/`
- **THEN** with 2025-11-25 the server reads the file, and with 2026-07-28 the call answers that the file lies outside the allowed directories

### Requirement: Progress and log messages

The host SHALL print each progress notification as it arrives, with its progress, total and message. With 2025-11-25 it SHALL print each log message with its level, logger and data. `level <level>` SHALL set the session's log level with 2025-11-25; with 2026-07-28 it SHALL print that logging is offered on 2025-11-25 only, and send nothing.

#### Scenario: Batch progress

- **WHEN** with 2025-11-25 the user converts `samples/grid-1000.csv`
- **THEN** progress lines counting the converted points appear before the result

#### Scenario: Log level

- **WHEN** with 2025-11-25 the user runs `level info` and creates a place
- **THEN** a log message about the created place appears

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
