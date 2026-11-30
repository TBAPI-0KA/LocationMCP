# service-events Specification

## Purpose
One server-sent event stream telling clients about changes to places and jobs as they happen, with resumption after a reconnect and a reset signal when events were missed.

## Requirements

### Requirement: Event stream

`GET /api/v1/events` SHALL answer 200 with `text/event-stream` and deliver every event published while the connection is open, each with an `id`, its type as `event` and a JSON `data` payload.

#### Scenario: Live event

- **WHEN** a client holds the stream open and a place is created
- **THEN** the client receives a `place.created` event whose data is the place

### Requirement: Place events

The service SHALL publish `place.created`, `place.updated` and `place.deleted` when a place is created, updated or deleted, each carrying the full place as the REST API represents it; a deletion SHALL carry the place as it was before.

#### Scenario: Update

- **WHEN** a place is patched
- **THEN** a `place.updated` event carries the place with its new values and `updatedAt`

#### Scenario: Deletion

- **WHEN** a place is deleted
- **THEN** a `place.deleted` event carries the place as it was

### Requirement: Job events

The service SHALL publish `job.progress` each time it stores a running job's progress, and `job.completed`, `job.failed` or `job.cancelled` when a job reaches that status, each carrying the job as `GET /api/v1/jobs/{id}` represents it.

#### Scenario: Progress and completion

- **WHEN** a client follows the stream while a job runs to completion
- **THEN** it receives `job.progress` events with `processed` never decreasing, then one `job.completed` with `processed` equal to `total`

#### Scenario: Cancellation

- **WHEN** a job is cancelled
- **THEN** a `job.cancelled` event carries the job with status `cancelled`

#### Scenario: Failure

- **WHEN** a job fails
- **THEN** a `job.failed` event carries the job with its `error`

### Requirement: Event ids

Event ids SHALL be integers that increase with every event published, and keep increasing across restarts of the service.

#### Scenario: Increasing ids

- **WHEN** a client receives several events
- **THEN** each id is greater than the one before

#### Scenario: After a restart

- **WHEN** the service restarts and publishes an event
- **THEN** its id is greater than every id published before the restart

### Requirement: Resumption

When a client connects with a `Last-Event-ID` from which the service's bounded event buffer can continue, the stream SHALL first deliver every buffered event after that id, then live events, with no gap and no duplicate.

#### Scenario: Reconnect

- **WHEN** a client disconnects after event n, three events are published, and it reconnects with `Last-Event-ID` n
- **THEN** it receives those three events in order, then live events

### Requirement: Reset

When a client connects with a `Last-Event-ID` from which the buffer cannot continue — older than its oldest event, not issued by this process, or malformed — the stream SHALL start with a `reset` event, telling the client to resynchronize over REST, whose `id` marks the current position, then deliver live events.

#### Scenario: Evicted events

- **WHEN** more events than the buffer holds were published after the client's `Last-Event-ID`
- **THEN** the first event the client receives is `reset`

#### Scenario: Id from before a restart

- **WHEN** a client reconnects to a restarted service with an id from the previous process
- **THEN** the first event the client receives is `reset`

#### Scenario: Resume after a reset

- **WHEN** a client reconnects with the id of the `reset` it received and no event was evicted since
- **THEN** it resumes without another `reset`

### Requirement: Heartbeats

The stream SHALL send a comment line at intervals of half the configured `idle_timeout_ms`, and SHALL stay open beyond the idle timeout while no event is published.

#### Scenario: Quiet stream

- **WHEN** a client holds the stream with `idle_timeout_ms` 2000 and no event is published for 5 s
- **THEN** it receives a comment about every second, and the stream is still open after the 5 s

### Requirement: Streams on shutdown

When shutdown starts, the service SHALL end every open event stream, so that open streams do not hold the shutdown for the grace period.

#### Scenario: Shutdown with an open stream

- **WHEN** shutdown is requested while a client holds the stream
- **THEN** the stream ends, and the process exits with status 0 before the grace period elapses

### Requirement: Stalled clients

The service SHALL end the stream of a client whose undelivered live events exceed the size of the event buffer, events replayed on resumption not counted, or which has taken no heartbeat for the configured `idle_timeout_ms`, so that a stalled client holds neither unbounded memory nor its stream forever; the client can resume with `Last-Event-ID`.

#### Scenario: Delivery stalls

- **WHEN** delivery to a client stops progressing and more events than the buffer holds are published
- **THEN** that client's stream is ended, and other clients keep receiving events

#### Scenario: Quiet stream stalls

- **WHEN** delivery to a client stops progressing and a heartbeat waits for it for the idle timeout while no event is published
- **THEN** that client's stream is ended
