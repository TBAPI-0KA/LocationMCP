## MODIFIED Requirements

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
