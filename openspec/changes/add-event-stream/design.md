## Context

Stage 3's MCP server follows one stream for everything, fans the events out to its clients, and recovers through `Last-Event-ID` and `reset`. The place and job services exist since the previous changes; this change gives them a bus to publish on.

## Decisions

### Event bus

`IEventBus`, a singleton in the container:

- `publish(type, data)` assigns the next id, appends the event to a ring buffer of 1000 events (a constant), and hands it to every subscriber synchronously.
- `subscribe(lastEventId, deliver)` decides between replay and reset and registers the subscriber in the same synchronous call, so no event falls between the backlog and live delivery, and none arrives twice.
- `close()` ends every subscription, and any subscription made afterwards ends at once.

The place service publishes after each write; the job service publishes `job.cancelled`; the runner publishes progress, completion and failure right after the corresponding update, startup recovery included.

### Ids

The counter starts at the process start time in microseconds (`Date.now() * 1000`). Ids then keep growing across restarts as long as a process publishes less than one event per microsecond of uptime, and a `Last-Event-ID` from an earlier process is always older than the new buffer. A counter starting at 1 would let an old id fall inside the new process's range and resume at the wrong event. The values stay below 2^53, so they are exact JavaScript numbers.

A `Last-Event-ID` L resumes when `oldest − 1 ≤ L ≤ latest`, where `latest` is the last id assigned (the start value minus one before any event) and `oldest` the oldest buffered id; anything else, malformed values included, gets `reset`, whose id is `latest`.

### Stream

`routes/events.ts` uses Hono's `streamSSE`: each event is written as `id`, `event` and `data` lines, a heartbeat as the comment `: heartbeat`. The handler runs until the client goes away (`onAbort`) or the bus ends the subscription.

### Idle timeout and heartbeats

Bun 1.4 does not count a response's own writes as activity: in a probe with `idleTimeout` 4 s, a stream writing a comment every second was closed after 4 s, while `server.timeout(request, 0)` kept it open for the full 12 s. So the stream disables the idle timeout for its own request — Bun passes the server as the second `fetch` argument, which Hono exposes as `c.env` — and every other request keeps it. Heartbeats still run, at half of `idle_timeout_ms`: a client that applies the service's idle timeout as its read timeout detects a dead service, and the service detects a dead client when a write fails. Rejected: heartbeats alone, which the probe disproved.

### Shutdown

`RunningService.stop()` calls `close()` on the bus before it drains requests: an open stream is a request that never finishes on its own, and would otherwise hold the shutdown for the whole grace period.

### Slow clients

Writes to one stream are chained. A subscriber whose undelivered events exceed the buffer size is ended instead of queued further; it reconnects with `Last-Event-ID` and resumes, or gets `reset`.

### OpenAPI

The route is in the document with `text/event-stream`; its description lists the event types and their payload schemas, which OpenAPI 3.1 cannot express per event.

### Tests

- Unit: the bus — ids and their seed, replay boundaries, eviction, each reset case, subscribing synchronously, `close()`, a stalled subscriber; the route through `app.request()` with a fake Bun server whose `timeout` is recorded.
- Integration: a real listener with a 2 s idle timeout — heartbeats, and a stream that outlives the timeout; place and job events end to end; shutdown with an open stream.
