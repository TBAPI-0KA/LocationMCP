## 1. Bus

- [ ] 1.1 `IEventBus`: seeded ids, ring buffer, replay or reset, `close()`, the slow-subscriber bound; unit tests for each rule

## 2. Stream

- [ ] 2.1 `GET /api/v1/events`: SSE framing, `Last-Event-ID`, idle timeout off for the stream, heartbeats at half the idle timeout; unit tests with a fake server; integration test with a stream outliving the idle timeout
- [ ] 2.2 Shutdown closes the bus before draining; integration test with an open stream

## 3. Publishers

- [ ] 3.1 The place service publishes `place.created`, `place.updated` and `place.deleted`; unit tests with a mocked bus
- [ ] 3.2 The job service and runner publish `job.progress`, `job.completed`, `job.failed` and `job.cancelled`, recovery included; unit tests with a mocked bus; integration test following a job on the stream

## 4. Documentation and verification

- [ ] 4.1 The stream in the OpenAPI document; `docs/development.md`: following it with `curl -N`
- [ ] 4.2 `scripts/test.sh` passes
