# mcp-legacy-features Specification

## Purpose
The features that MCP 2026-07-28 deprecates through SEP-2577 — sampling, roots and logging — as the server offers them to clients of earlier revisions only. They are documented as deprecated, and nothing on the 2026-07-28 path depends on them.

## Requirements

### Requirement: Legacy clients only

The server SHALL send sampling requests, roots requests and log notifications only to clients that negotiated a revision earlier than 2026-07-28, and SHALL NOT send them to a 2026-07-28 client. It SHALL ignore the `io.modelcontextprotocol/logLevel` value of a 2026-07-28 request's `_meta`.

#### Scenario: Modern client

- **WHEN** a 2026-07-28 client calls tools, including `convert_file` and a batch job, with a `logLevel` in `_meta`
- **THEN** the server sends it no sampling request, no roots request and no log notification

#### Scenario: Legacy client

- **WHEN** a 2025-11-25 client that declared `roots` calls `convert_file`
- **THEN** the server may send it `roots/list`

### Requirement: Logging capability

The `initialize` result SHALL declare the `logging` capability, and the `server/discover` result SHALL NOT.

#### Scenario: Initialize

- **WHEN** a client initializes with 2025-11-25
- **THEN** the result's capabilities include `logging`

#### Scenario: Discover

- **WHEN** a client sends `server/discover` for 2026-07-28
- **THEN** the result's capabilities do not include `logging`

### Requirement: Log level

The server SHALL keep a log level per legacy session, `info` until the client sets one with `logging/setLevel`, and SHALL send the session no message below that level.

#### Scenario: Default level

- **WHEN** a legacy client has not set a level and a call produces a debug message
- **THEN** the client receives no debug message

#### Scenario: Level lowered

- **WHEN** a legacy client sets the level to `debug` and then calls a tool
- **THEN** it receives the debug message for that call

#### Scenario: Level raised

- **WHEN** a legacy client sets the level to `warning` and then creates a place
- **THEN** it receives no info message

### Requirement: Log messages

The server SHALL send log notifications with the logger name `location-mcp`, only to legacy sessions, and SHALL NOT put the arguments or results of a call in any of them.

- at `info`, to the session whose call submits a job, when the job is submitted and when it ends, with the number of points and the duration;
- at `info`, to the session whose call creates, updates or deletes a place;
- at `debug`, to the session that makes a tool call, with the size of its arguments.

#### Scenario: Job messages

- **WHEN** a legacy client at level `info` calls `convert_points`
- **THEN** it receives one message when the job is submitted and one when it ends, with the number of points and the duration

#### Scenario: Place change

- **WHEN** a legacy client at level `info` creates a place
- **THEN** it receives an info message from `location-mcp` about the creation, and no other session receives it

#### Scenario: No content

- **WHEN** a legacy client at level `debug` calls `create_place` with a name
- **THEN** the debug message carries the size of the arguments and not the name

### Requirement: Warning messages

The server SHALL send a `warning` log message from `location-mcp` to the legacy session whose tool call finds the service unreachable, and to every legacy session when the event feed disconnects or reconnects. A feed warning still waiting for a session SHALL be replaced by the next one, so that a session that falls behind learns the feed's latest state.

#### Scenario: Service unreachable

- **WHEN** the service is unreachable during a legacy client's tool call
- **THEN** the client receives a warning message from `location-mcp`

#### Scenario: Feed disconnect

- **WHEN** the event feed disconnects while two legacy sessions are open
- **THEN** both receive a warning message, and so does each when it reconnects

#### Scenario: Feed changes while behind

- **WHEN** the event feed disconnects and reconnects while a legacy session's warning about the disconnection is still waiting
- **THEN** the session receives one warning, which says that the feed is connected

### Requirement: Describe a place by sampling

`describe_place` SHALL ask the client's model, with a `sampling/createMessage` request, for one factual sentence about the place with the given `id`, as a gazetteer would give it, and SHALL store the returned text as the place's description and return the updated place. It SHALL answer with an `isError` result, storing nothing, when the client refuses, fails, or answers without text. Its annotations SHALL be not read-only, destructive, not idempotent and closed-world.

#### Scenario: Described

- **WHEN** a legacy client that declared `sampling` calls `describe_place` and its model answers with a sentence
- **THEN** the place's description is that sentence, and the result carries the updated place

#### Scenario: Refused

- **WHEN** the client refuses the sampling request
- **THEN** the result is an `isError` result, and the place's description is unchanged

#### Scenario: No text

- **WHEN** the client answers with content that is not text
- **THEN** the result is an `isError` result, and the place's description is unchanged

#### Scenario: Unknown place

- **WHEN** `describe_place` is called with an id that no place has
- **THEN** the result is an `isError` result naming the id, and no sampling request is sent

### Requirement: Availability of describe_place

The server SHALL list `describe_place` only to a client that negotiated a revision earlier than 2026-07-28 and declared `sampling`, and SHALL answer a call to it from any other client as an unknown tool.

#### Scenario: Legacy client with sampling

- **WHEN** a 2025-11-25 client that declared `sampling` lists the tools
- **THEN** `describe_place` is among them

#### Scenario: Legacy client without sampling

- **WHEN** a 2025-11-25 client that did not declare `sampling` lists the tools
- **THEN** `describe_place` is not among them

#### Scenario: Modern client

- **WHEN** a 2026-07-28 client lists the tools, or calls `describe_place`
- **THEN** the tool is not listed, and the call is a protocol error for an unknown tool

### Requirement: Client roots

For a client that negotiated a revision earlier than 2026-07-28 and declared `roots`, the server SHALL ask `roots/list` when `convert_file` needs the roots and none are kept, keep the answer until the client sends `notifications/roots/list_changed`, and ask again on the next use after that. A call SHALL NOT wait for another call's request, and a call cancelled while its client answers SHALL end at once. The configured `[files] roots` SHALL apply in every case.

#### Scenario: Roots asked once

- **WHEN** a legacy client that declared `roots` calls `convert_file` twice
- **THEN** the server sent `roots/list` once

#### Scenario: Roots changed

- **WHEN** the client sends `notifications/roots/list_changed` and then calls `convert_file`
- **THEN** the server sends `roots/list` again

#### Scenario: Cancelled while asked

- **WHEN** a legacy client cancels `convert_file` while the server waits for its answer to `roots/list`
- **THEN** the call ends at once, without reading the file or creating a job

### Requirement: Root resolution

The server SHALL turn a client's `file://` roots into canonical local paths, SHALL ignore roots with other schemes and roots whose path does not exist, and SHALL offer only files under the configured roots in the path completion of the `convert-file` prompt.

#### Scenario: Non-file root

- **WHEN** the client's roots include an `https://` URI
- **THEN** that root is ignored and the others apply

#### Scenario: Missing directory

- **WHEN** the client's roots include a `file://` URI whose directory does not exist
- **THEN** that root is ignored

#### Scenario: Prompt completion

- **WHEN** a legacy client with roots completes the `path` argument of the `convert-file` prompt
- **THEN** the suggestions come from the configured roots only
