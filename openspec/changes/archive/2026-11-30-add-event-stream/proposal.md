## Why

Stage 3's MCP server must learn about place changes and job progress as they happen, to send resource-updated, progress and task notifications, without polling. One event stream with resumption gives it that, and tells it when it missed events and must resynchronize.

## What Changes

- `GET /api/v1/events` as server-sent events: `place.created`, `place.updated`, `place.deleted`, `job.progress`, `job.completed`, `job.failed`, `job.cancelled`, each with an increasing integer `id` and the full resource as JSON payload.
- Resumption through `Last-Event-ID` from a bounded in-memory ring buffer; a resume point the buffer no longer holds gets a `reset` event, telling the client to resynchronize over REST.
- Heartbeat comments, the first at once and then at half the idle timeout; the stream turns the idle timeout off for itself.
- Open streams end when shutdown starts; a client that stops reading is disconnected before its live backlog outgrows the buffer, or when a heartbeat stays unwritten for the idle timeout.
- An event bus behind an interface in the container, published to by the place service, the job service and the job runner.
- Place events are published inside the write transaction, before the commit.
- Startup order: interrupted jobs are failed before the service listens, queued ones resume after it; each step that fails is logged as fatal and the process exits with status 1.
- Shutdown runs every step even when one fails, and the process exits with status 1 on a failure.
- A job whose start fails is failed from `queued`.
- The JSON-body routes document 400 (validation problem details, or plain problem details for a body that is not JSON), 413, 415 and 500.

## Impact

- New capability: `service-events`.
- No new dependency, no new configuration key.
