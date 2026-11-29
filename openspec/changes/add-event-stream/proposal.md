## Why

Stage 3's MCP server must learn about place changes and job progress as they happen, to send resource-updated, progress and task notifications, without polling. One event stream with resumption gives it that, and tells it when it missed events and must resynchronize.

## What Changes

- `GET /api/v1/events` as server-sent events: `place.created`, `place.updated`, `place.deleted`, `job.progress`, `job.completed`, `job.failed`, `job.cancelled`, each with an increasing integer `id` and the full resource as JSON payload.
- Resumption through `Last-Event-ID` from a bounded in-memory ring buffer; a resume point the buffer no longer holds gets a `reset` event, telling the client to resynchronize over REST.
- Heartbeat comments at half the idle timeout; the stream turns the idle timeout off for itself.
- Open streams end when shutdown starts; a client that stops reading is disconnected before its backlog outgrows the buffer.
- An event bus behind an interface in the container, published to by the place service, the job service and the job runner.

## Impact

- New capability: `service-events`.
- No new dependency, no new configuration key.
