## Context

Stage 3's MCP server follows one stream for everything, fans the events out to its clients, and recovers through `Last-Event-ID` and `reset`. The place and job services exist since the previous changes; this change gives them a bus to publish on.

## Decisions

### Event bus

`IEventBus`, a singleton in the container:

- `publish(type, data)` assigns the next id, appends the event to a ring buffer of 1000 events (a constant), and hands it to every subscriber synchronously.
- `subscribe(lastEventId, deliver)` decides between replay and reset and registers the subscriber in the same synchronous call, so no event falls between the backlog and live delivery, and none arrives twice.
- `close()` ends every subscription, and any subscription made afterwards ends at once.

The place service publishes inside the write transaction; the job service publishes `job.cancelled`; the runner publishes progress, completion and failure right after the corresponding update, startup recovery included. A job whose start fails is failed from `queued`, so that it does not stay behind as a queued row nothing runs.

### Publishing within the transaction

The place repository calls a callback with the stored record before it commits, while an update or a deletion still holds the row lock. A later change of the same place waits for that lock, so its event is published later: events of one place follow the order of its writes. Publishing after the commit would let two writes of one place publish in either order.

The trade-off: a commit that fails after the publish leaves an event for a change that never happened. Rare, and a client resynchronizing over REST sees the truth; the alternative loses the ordering.

### Ids

The counter starts at the process start time in microseconds (`Date.now() * 1000`). Ids then keep growing across restarts as long as a process publishes less than one event per microsecond of uptime, and a `Last-Event-ID` from an earlier process is always older than the new buffer. A counter starting at 1 would let an old id fall inside the new process's range and resume at the wrong event. The values stay below 2^53, so they are exact JavaScript numbers.

A `Last-Event-ID` L resumes when `oldest − 1 ≤ L ≤ latest`, where `latest` is the last id assigned (the start value minus one before any event) and `oldest` the oldest buffered id; anything else, malformed values included, gets `reset`, whose id is `latest`.

### Stream

`routes/events.ts` uses Hono's `streamSSE`: each event is written as `id`, `event` and `data` lines, a heartbeat as the comment `: heartbeat`. The handler runs until the client goes away (`onAbort`) or the bus ends the subscription. Once it ends without an abort, the request gets its idle timeout back, which closes a connection whose client stopped reading.

### Idle timeout and heartbeats

Bun 1.4 does not count a response's own writes as activity: in a probe with `idleTimeout` 4 s, a stream writing a comment every second was closed after 4 s, while `server.timeout(request, 0)` kept it open for the full 12 s. So the stream disables the idle timeout for its own request — Bun passes the server as the second `fetch` argument, which Hono exposes as `c.env` — and every other request keeps it. Heartbeats still run: the first at once, because Bun sends the response headers only with the first chunk of the body, then one every half of `idle_timeout_ms`. A client that applies the service's idle timeout as its read timeout detects a dead service, and the service detects a dead client when a write fails. Rejected: heartbeats alone, which the probe disproved.

### Shutdown

`RunningService.stop()` runs these steps in order: `close()` on the bus, so that no open stream holds the drain, which is a request that never finishes on its own; the drain of in-flight requests within the grace period; the server stop; the job runner stop; the disposal of the container. Every step runs even when one before it fails, so that the data source closes in any case; the failures then reject the shutdown as an `AggregateError`, and `main.ts` logs it as fatal and exits with status 1.

### Startup

`main.ts` runs the migrations, then `failInterrupted()` before the service listens, then starts listening, then `resumeQueued()`. Resuming only after listening means a service that fails to listen leaves its queued jobs queued, not stranded as running. Each step that fails is logged as fatal and ends the process with status 1.

### Slow clients

Writes to one stream are chained, and two rules end a stalled subscription; it reconnects with `Last-Event-ID` and resumes, or gets `reset`.

- Only the live backlog counts: a subscriber whose undelivered live events fill the buffer size is ended instead of queued further. The events a resumption replays are bounded by the buffer already and do not count.
- Only one heartbeat is pending at a time. A heartbeat still unwritten after the idle timeout (two intervals) ends the subscription, which catches a client that stopped reading on a stream without events, where the bound above would never trigger.

The honest limit: a write stays pending only once the socket buffers are full. A client that stops reading on a quiet stream is therefore held until enough data accumulates to fill them, or until TCP gives up; the rules above bound the service's own queue, not the time to notice.

### OpenAPI

The route is in the document with `text/event-stream`; its description lists the event types and their payload schemas, which OpenAPI 3.1 cannot express per event. The JSON-body routes document 400, with validation problem details or, for a body that is not JSON, plain problem details, and 413, 415 and 500.

### Tests

- Unit: the bus — ids and their seed, replay boundaries, eviction, each reset case, subscribing synchronously, `close()`, a stalled subscriber; the route through `app.request()` with a fake Bun server whose `timeout` is recorded.
- Integration: a real listener with a 2 s idle timeout — heartbeats, and a stream that outlives the timeout; place and job events end to end; shutdown with an open stream.
