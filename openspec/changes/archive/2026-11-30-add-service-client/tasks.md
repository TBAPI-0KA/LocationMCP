## 1. Crate and DTOs

- [x] 1.1 Add `mcp/crates/location-client` to the workspace with its dependencies and the `mocks` feature; shared versions in `[workspace.dependencies]`
- [x] 1.2 DTO modules for coordinates, conversions, measurements, places, jobs, problems and events; unit tests for the JSON shapes: camelCase, absent optional members, `PlacePatch` with `description: null`, unknown response members ignored

## 2. REST client

- [x] 2.1 `ServiceError` and the status-and-body mapping in `error.rs`; unit tests for a validation problem with pointers and parameters, a 404, a 409 with `jobStatus`, a non-problem error body, and display texts free of URLs
- [x] 2.2 The `LocationService` trait and `HttpLocationService` with `HttpClientConfig`, the connect-timeout constant and percent-encoded ids, `.` and `..` answered as not found without a request; covered by the integration tests of 4.2

## 3. Event feed

- [x] 3.1 `FeedSignal`, the `EventFeed` trait, `EventConnector` with its HTTP implementation, and the follower task with backoff, stall detection and resumption; unit tests with a mocked connector under paused time: resume with the last id, backoff growth and cap, stall then reconnect, `reset` then `Reset`, lagging subscriber then `Reset`, one connection for several subscribers
- [x] 3.2 The service refuses an `idle_timeout_ms` of 90000 or more at startup, naming the heartbeat; unit test in `config.test.ts`

## 4. Integration tests and infrastructure

- [x] 4.1 `config/location-service.mcp-test.toml` and `mcp_integration` in `scripts/lib/test-mcp.sh`: require the test database, start the service natively, wait for readiness with a deadline, run the Cargo integration tests, stop the service on exit
- [x] 4.2 Integration tests in `mcp/crates/location-client/tests/integration`: a round trip for every method, a validation problem, a 404, a 409, a batch followed to `job.completed` and its result, a cancelled job, replay with an earlier `Last-Event-ID`, `Reset` for an id the service cannot continue from; unique place-name suffixes
- [x] 4.3 Record port 43263 in `openspec/project.md`

## 5. Verify and document

- [x] 5.1 `docs/development.md`: the MCP integration group needs Bun and the test database, and starts a service instance on 43263
- [x] 5.2 `scripts/test.sh` passes
