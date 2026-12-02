## Why

Every MCP feature of stage 3 calls the location service, and several follow its changes. The REST API and the event stream need one typed client behind traits, so the MCP surface never touches HTTP, and the client needs tests against a real service rather than against assumptions about it.

## What Changes

- New crate `mcp/crates/location-client`: DTOs mirroring `@location-mcp/contracts`, the `LocationService` trait with an HTTP implementation, and `ServiceError`, which maps problem details, an unreachable service, a timeout and a malformed reply.
- The location service refuses an `idle_timeout_ms` of 90000 or more, so that its event stream's heartbeat comes within the follower's stall timeout.
- `EventFeed`: a trait and its follower, one background task per process on `GET /api/v1/events`, which resumes with `Last-Event-ID`, backs off between reconnects, detects a stalled connection and tells subscribers when they must resynchronize.
- A second service instance for the MCP integration tests: `scripts/test.sh` starts it natively from the Bun workspace on 127.0.0.1:43263 against `location_test`, with `config/location-service.mcp-test.toml`.
- The client's unit tests run the follower against a mocked connector under paused time; its integration tests run every method and the feed against that instance.

## Impact

- New capability: `service-client`. `dev-environment` gains the MCP test service instance, and `service-runtime` keeps the idle timeout below 90 seconds.
- Port 43263 is taken; 43264–43269 stay reserved. `openspec/project.md` records it.
- The MCP integration group of `scripts/test.sh` now needs Bun and the test database. `docs/development.md` says so.
- New dependencies: `eventsource-stream`, `futures`, `async-trait`, `mockall`, and features of `reqwest` and `tokio`.
