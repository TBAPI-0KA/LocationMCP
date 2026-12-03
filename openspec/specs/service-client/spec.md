# service-client Specification

## Purpose
A typed Rust client for the location service: its REST endpoints, its problem details and its event stream. The MCP server uses it for every call it makes to the service, so protocol handling never touches HTTP.

## Requirements

### Requirement: Typed requests and responses

The client SHALL expose one method per service endpoint the MCP server uses — conversion, distance, destination, area, the place operations, nearby search, batch submission, and job status, result and cancellation — taking and returning typed values whose JSON uses the service's camelCase member names. It SHALL omit absent optional members from requests and SHALL ignore members of responses that it does not know.

#### Scenario: Optional members

- **WHEN** a place is created without a description
- **THEN** the request body has no `description` member

#### Scenario: Unknown response member

- **WHEN** the service answers with a member the client does not define
- **THEN** the call succeeds and the member is ignored

#### Scenario: Round trip

- **WHEN** a client creates a place, reads it, updates it and deletes it against a running service
- **THEN** each call returns the place as the service holds it at that step

### Requirement: Place patch semantics

A patch SHALL distinguish an absent `description` from a null one: absent leaves the description unchanged, null removes it.

#### Scenario: Remove a description

- **WHEN** a patch sets `description` to null
- **THEN** the request body carries `"description": null`
- **AND** the updated place has no description

#### Scenario: Leave a description alone

- **WHEN** a patch sets only `name`
- **THEN** the request body has no `description` member

### Requirement: Problem details mapping

A reply with an error status SHALL become an error that carries the problem document's `type`, `title`, `status`, `detail`, `errors` (each with `detail` and a `pointer` or a `parameter`) and `jobStatus`, as far as the service sent them. An error reply whose body is not a problem document SHALL become a problem with type `about:blank` and the reply's status.

#### Scenario: Validation problem

- **WHEN** the service answers 400 with errors at `#/point/latitude` and at the parameter `limit`
- **THEN** the error lists both, each with its `detail` and its pointer or parameter

#### Scenario: Not found

- **WHEN** a place that does not exist is read
- **THEN** the error has status 404

#### Scenario: Name taken

- **WHEN** a place is created with a name that is already in use
- **THEN** the error has status 409 and the type `/api/v1/problems/place-name-taken`

#### Scenario: Plain HTTP error

- **WHEN** an error reply carries a body that is not JSON
- **THEN** the error has type `about:blank` and the reply's status

### Requirement: Failures without internals

Errors SHALL be one of: the service's problem document, the service being unavailable (connection refused or reset, name resolution), a timeout, or a reply that is not the expected JSON. Their display text SHALL be a fixed sentence that holds no URL, no status line and no response body.

#### Scenario: Service down

- **WHEN** nothing listens at the configured address
- **THEN** the call fails as unavailable, and the error's text names no address

#### Scenario: Slow service

- **WHEN** the service does not answer within the configured request timeout
- **THEN** the call fails as a timeout

#### Scenario: Malformed success

- **WHEN** a success reply carries a body that is not the expected JSON
- **THEN** the call fails as an unexpected response, and the error's text holds none of the body

### Requirement: Event stream following

The client SHALL follow the service's event stream and deliver each service event, with its id, type and payload, to every subscriber of the feed, in the order of the stream.

#### Scenario: Job to completion

- **WHEN** a batch is submitted while a subscriber follows the feed
- **THEN** the subscriber receives `job.progress` events and then `job.completed` for that job
- **AND** the job's result can be read

#### Scenario: Place events

- **WHEN** a place is created, updated and deleted
- **THEN** the subscriber receives `place.created`, `place.updated` and `place.deleted`, each carrying the place

### Requirement: Single connection

The client SHALL hold one connection to the event stream per process, whatever the number of subscribers.

#### Scenario: Several subscribers

- **WHEN** three subscribers follow the feed
- **THEN** the service sees one open connection to its event stream, and every subscriber receives each event

### Requirement: Resumption

After a dropped connection the client SHALL reconnect with the id of the last event it received in `Last-Event-ID`, so that the service replays what was missed.

#### Scenario: Reconnect after a drop

- **WHEN** the connection drops after event 7 and the client reconnects
- **THEN** the request carries `Last-Event-ID: 7`

#### Scenario: Replay

- **WHEN** a client connects with an earlier `Last-Event-ID` while the service still holds the later events
- **THEN** it receives those events in order

### Requirement: Reset signalling

The feed SHALL deliver a `Reset` signal when subscribers must resynchronize: when the service sends `reset`, when the client connects without an event id to resume from, its first connection included, and when a subscriber has fallen behind the feed's buffer.

#### Scenario: Service reset

- **WHEN** the service starts a stream with `reset` because it cannot continue from the client's `Last-Event-ID`
- **THEN** subscribers receive `Reset`

#### Scenario: First connection

- **WHEN** the client connects to the event stream for the first time
- **THEN** subscribers receive `Connected`, then `Reset`

#### Scenario: Slow subscriber

- **WHEN** a subscriber does not read while the feed delivers more signals than its buffer holds
- **THEN** that subscriber receives `Reset` instead of the lost signals
- **AND** the other subscribers are unaffected

### Requirement: Connection signals

The feed SHALL tell subscribers when it connects to the stream and when it loses the connection.

#### Scenario: Service stops

- **WHEN** the service stops while the feed is connected
- **THEN** subscribers receive `Disconnected`, and `Connected` again once the service is back

### Requirement: Reconnect backoff

After a lost connection, and after a failed attempt to connect, the client SHALL wait before the next attempt, starting at 500 ms and doubling up to 30 s, and SHALL start again from 500 ms after a connection that delivered data.

#### Scenario: Service stays down

- **WHEN** every attempt to connect fails
- **THEN** the waits between attempts are 500 ms, 1 s, 2 s, 4 s and so on, never more than 30 s

#### Scenario: Recovery

- **WHEN** a connection delivers data and then drops
- **THEN** the next wait is 500 ms

### Requirement: Stall detection

The client SHALL treat a connection from which nothing arrives for 45 seconds, neither an event nor a heartbeat comment, as lost, close it and reconnect.

#### Scenario: Silent connection

- **WHEN** a connection delivers nothing for 45 seconds
- **THEN** the client closes it, and subscribers receive `Disconnected`
- **AND** the client connects again with the last event id

#### Scenario: Heartbeats only

- **WHEN** a connection delivers only heartbeat comments, at least every 15 seconds
- **THEN** the client stays connected
