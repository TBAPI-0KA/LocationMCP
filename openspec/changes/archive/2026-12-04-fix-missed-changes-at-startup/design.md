## Context

`EventFollower` opens the service's event stream in the background, so the server starts and serves while the service is down. The service sends a connection without `Last-Event-ID` only the events published after it opens. `FollowerTask::follow` signals `Reset` on such a connection only when it has connected before, so nothing covers what changed before the first connection. Yet the server acknowledges `subscriptions/listen` streams (2026-07-28) and `resources/subscribe` (2025-11-25) from startup. A change made between an acknowledgement and the first connection, about the first one or two seconds of a stdio server, reaches nobody.

## Decisions

### The follower

`FollowerTask::follow` signals `Reset` after `Connected` on every connection without a last event id, the first one included, and the `connected_before` field goes. The order stays `Connected`, then `Reset`, as on reconnections.

### The subscribers stay as they are

- `EventRelay` turns a reset into a list change and an update of every followed URI, so whoever followed a URI before the first connection hears of it once the feed connects.
- A `FeedJobWatcher` alive at the first connection reads its job on `Connected` and again on `Reset`. After that it also reads the job once per poll interval, as after any reset.

### Rejected

- Holding acknowledgements until the feed connects: that would block subscriptions while the service is down, and the server is meant to start and serve then.
- Signalling the reset only when someone is subscribed: the follower does not know its subscribers, and a reset on an empty hub costs one list change at most.

### Side effect

Sessions and streams that listen before the first connection receive one `list_changed` and an update of each URI they follow once it opens, even when nothing changed. The list change reaches every 2025-11-25 session and every 2026-07-28 stream that listens for `resourcesListChanged`.

### The end-to-end tests

- `changes` makes each change once on every target and waits for its notification: before a stdio server's feed first connects, the reset covers the change.
- `batches` keeps `Host::until_printed` on 2025-11-25 over stdio. It waits for a progress notification, but until the feed first connects the watcher reads the job only once per poll interval (1 s), and the 40 points of `samples/capitals.csv` can be converted before any read finds progress to report.
