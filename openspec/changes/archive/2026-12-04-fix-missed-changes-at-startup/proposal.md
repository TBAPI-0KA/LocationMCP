## Why

The MCP server acknowledges `subscriptions/listen` streams and `resources/subscribe` from startup, before its event follower first connects to the service's event stream. The service sends a connection without `Last-Event-ID` only live events, and the follower signals a reset on such a connection only when it reconnects, never on the first one. A change made in that window, about the first one or two seconds of a stdio server, reaches nobody, although a stream is documented to miss no change after its acknowledgement. The end-to-end tests work around it by repeating each change over stdio until its notification arrives.

## What Changes

- `location-client`: the follower signals `Reset` after `Connected` on every connection without an event id, the first one included.
- The end-to-end scenario of change notifications makes each change once on every target. The batch scenario still repeats its conversion over stdio on 2025-11-25, where the call can miss the progress of a short batch, as the design describes.
- `docs/architecture.md` and `docs/mcp-features.md` describe the reset of the first connection.

## Impact

- `service-client`: the reset signalling covers the first connection.
- `mcp-resources`: a client that subscribes before the event feed first connects receives what changed meanwhile.
- Sessions and streams that listen before the first connection receive the reset's notifications once it opens, even when nothing changed.
- No new dependency.
