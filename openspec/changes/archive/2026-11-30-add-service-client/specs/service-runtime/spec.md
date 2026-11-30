## MODIFIED Requirements

### Requirement: Idle timeout

The service SHALL close a connection that stays idle after a request for longer than the configured `idle_timeout_ms`, and SHALL accept as that value only a whole number of seconds from 1 to 89, expressed in milliseconds: the event stream's heartbeat comes at half the idle timeout and has to come within the 45-second stall timeout of the MCP server's event feed.

#### Scenario: Idle connection

- **WHEN** a client sends a request, then keeps the connection open without sending anything for longer than the idle timeout
- **THEN** the service closes the connection

#### Scenario: Invalid timeout

- **WHEN** `idle_timeout_ms` is 1500 or 300000
- **THEN** the service exits with a non-zero status before listening, naming `http.idle_timeout_ms`

#### Scenario: Heartbeat beyond the stall timeout

- **WHEN** `idle_timeout_ms` is 90000
- **THEN** the service exits with a non-zero status before listening, naming `http.idle_timeout_ms` and the heartbeat as the reason
