## Context

The tools of `add-mcp-tools` return places and the batch changes create jobs; this change lets a host address them by URI. The umbrella (`mcp-server`) fixes the resource names, the error policy and the caching hints. rmcp has no URI-template matcher, no fan-out for `subscriptions/listen`, and builds a handler per request on stateless HTTP, so the subscription state lives in one shared component.

## Decisions

### Modules

The server crate gains two modules beside `tools`:

- `resources`: the templates, `list` and `read`, the builders of a place's listing entry and link, and the error mapping; `resources::uri` holds `ResourceUri`, `resources::completion` the completion.
- `subscriptions`: the `SubscriptionHub` and `NotificationTarget` traits and the listen filter; `subscriptions::hub` holds `InMemorySubscriptionHub`, `subscriptions::relay` the `EventRelay`.

Like the tools, the resource and completion handlers are public functions over `&dyn LocationService`, which `LocationMcpServer` calls and the unit tests call directly; the handler adds the cache hints.

### URIs

`ResourceUri` in `resources::uri` is `Place(id)`, `Job(id)` or `JobResult(id)`: `FromStr` parses a URI, `Display` builds one. It accepts exactly the three templates: the `location` scheme, host `places` or `jobs`, an id, and for jobs an optional `/result` segment. The id is a UUID in the form the service writes, 8-4-4-4-12 lowercase hexadecimal digits, so a subscribed URI is spelled exactly as the notifications about it will be. Anything else is `MalformedUri`. The parser also tells a subscription whether a URI matches a template, so `resources/subscribe` and `subscriptions/listen` honor the same set.

### Listing and pagination

`resources/list` asks the service for one page of places and wraps its opaque cursor as the MCP cursor, unchanged: the service already rejects a cursor it cannot decode, and the server maps that validation problem to `-32602`. The page size is a constant of 50, the service default. Each place becomes a resource with:

- `uri` and `name` (the place name);
- `title`, the place name as well;
- `description`, the place's description when it has one, otherwise its coordinates in words ("48.8584 degrees north, 2.2945 degrees east, 0 m height");
- `mimeType` `application/json`;
- `annotations.lastModified`, the place's `updatedAt`.

Jobs cannot be listed, since the service has no endpoint for it; they are templates only.

### Reading

`resources/read` returns one `application/json` text content holding the service's JSON representation of the place, the job, or the job result. For the result of a job that has not completed, the service answers `409 job-not-completed` with the job's `jobStatus`, and the handler turns that into `-32602` naming the status: one request, and no race between reading the job and reading its result. The error mapping follows the umbrella: unknown place or job and malformed URI are `-32602` with `data.uri`, which rmcp reports as `-32002` to legacy clients; an unreachable service is `-32603` with a fixed message.

The handler answers an unknown resource with rmcp's not-found error, `-32002`, and rmcp's dispatch turns it into `-32602` for 2026-07-28 clients. A 404 and a validation problem about the id both mean no such place or job: the parser checks the id's form, and the service may still reject a UUID of the right form. `resources::unknown_id_error` holds that rule, the caller's not-found error for either and `service_error` for anything else, so that every handler that reads what an id names shares it. The texts name the place or job, as the tools do ("No place with id `…`."), and a malformed URI's text names the three templates. `resources::service_error` maps the other failures of the service, for listings, reads and completion alike: `Unavailable` and `Timeout` become the tools' fixed sentence "The location service is unavailable. Try again shortly.", anything else their "unexpected response" sentence.

### Caching

`resources/list` and `resources/read` carry `ttlMs` 0 (`LIVE_TTL_MS`), `resources/templates/list` carries 300000 (`LISTING_TTL_MS`, as the tool listing), all `public`, set where the handler builds each result; legacy clients get none, as rmcp strips them.

### Completion

`complete` answers for `ref/resource` with the URI `location://places/{id}` and the argument `id`; anything else gets an empty completion. The matcher is a pure function over a slice of places: a place matches when its id, or its name compared case-insensitively, starts with the typed value. Matches are sorted by name and then id, the first 100 become the values, and `total` and `hasMore` are set when more match. The values are the ids, which is what a resource URI needs.

The handler fills the slice by paging through the service, 100 places a request, up to 1,000 places (`SCAN_LIMIT`); beyond that, completion matches only among those places. The matcher, `resources::completion::place_ids`, is the helper that `add-mcp-prompts` reuses for place arguments. Job ids get no completion, since jobs cannot be listed. A failure of the service during the scan is `-32603`, as for a listing.

### Resource links

`resources::place_link` builds the resource of a place's `resource_link`: its URI, its name, `application/json`, and the same description as in the listing. `resources::place_resource`, the listing entry, is that link plus the title and `annotations.lastModified`, so the listing and the tools describe a place in one place.

The four place tools append one item per place to their content, after the text copy of the structured content. `create_place` and `update_place` link the one place, `list_places` every place of the page, and `find_nearby_places` every place found. `delete_place` links nothing, since the place is gone. The tools' output types say which places they hold through the `LinkedPlaces` trait in `tools/mod.rs`, implemented for `Place`, `PlaceList` and `NearbyPlaceList`; `linked_route` builds the route of a tool whose output links its places, and `route` that of every other tool, `delete_place` included. Both build the result as `Json` did, structured content and its text copy, and `linked_route` appends the links.

### The subscription hub

`SubscriptionHub` is a trait in the server crate with one in-memory implementation, `InMemorySubscriptionHub`, shared behind an `Arc` by every handler clone and created once by the composition root. It holds two kinds of listeners:

- **Listeners of 2026-07-28**, each with the `SubscriptionSink` rmcp provides and the filter the server accepted. `accepted_subscription_filter` notes the hub's position before rmcp sends the acknowledgement; `listen` registers the sink with `add_listener` from that position, waits for `context.cancelled()` or for the hub to drop the stream, and removes it with `remove_listener`; returning ends the stream with the `subscriptions/listen` result.
- **Legacy sessions**, each with its `Peer` and the URIs it subscribed to, in a `LegacySession` entry, the hub's home for what a legacy session keeps. A session registers when it initializes and leaves the hub when its session closes, never before: a send to it that fails or times out loses that one notification. `resources/subscribe` and `resources/unsubscribe` change its URIs.

The hub exposes `list_changed()` and `updated(uri)`, which deliver to every matching listener: a 2026-07-28 sink only gets what its filter accepted (rmcp's sink filters and tags the notifications with the subscription id), a legacy session gets `notifications/resources/list_changed` always, and `notifications/resources/updated` only for URIs it subscribed to. `subscribed_uris()` lists every URI some listener follows, for the reset. A failed send removes a listen stream and does not stop the others.

The hub reaches sinks and peers through `NotificationTarget`, a trait the server crate implements for rmcp's `SubscriptionSink` and `Peer<RoleServer>`, so the unit tests stand mocks in for both. Its two methods return an owned boxed future instead of being `async`: the hub can then queue the send for its recipient, and a mock can return a future that never completes, which is how the unit tests model a listener that stops reading.

Every recipient, listen stream or legacy session, has an outbox, private to the hub: its pending sends, oldest first, and a task of its own that makes them one at a time, each bounded by `DELIVERY_TIMEOUT`, 5 s. `list_changed` and `updated` only add to the outboxes and return, so neither the hub nor the relay ever waits for a client, and a client slow to take its notifications delays no other. An outbox holds the owned futures of `NotificationTarget` by what they notify, the list or a URI, and does not add a notification still pending: it holds at most one list change and one update per URI, so it is bounded by what its recipient follows, needs no capacity and drops nothing for being behind. A send leaves the outbox before it is made, so a change during the send queues a new one. A send that fails or times out drops a listen stream, and costs a legacy session that one notification while its task moves on to the next. The task waits on a `Notify` while the outbox is empty; the outbox's drop guard cancels it when the entry leaves the hub, by `remove_listener`, `close_session` or an eviction, which drops the send in progress and the pending ones with the target, so no task outlives its recipient. The hub's methods await nothing, so `SubscriptionHub` is a synchronous trait, and the hub's mutex is never held across an await. `add_listener` returns a `Listening` with a cancellation token, `evicted`, which the hub cancels when it drops the stream; `listen` then returns, so the stream ends with the `subscriptions/listen` result and the client knows to listen again, rather than waiting on a stream that receives nothing more.

rmcp sends the acknowledgement of `subscriptions/listen` in `SubscriptionContext::establish`, after `accepted_subscription_filter` and before `listen`, so an event relayed in between would reach no stream although its client already listens. The hub therefore counts its notifications, its position, and keeps the latest `REPLAY_CAPACITY` (64) with their positions. `accepted_subscription_filter`, the one hook before the acknowledgement, notes the position; `add_listener(target, filter, since)` registers the stream and, under the same lock, makes what the stream accepts of the notifications after `since` the first content of its outbox, each once: a list change, then each updated URI. A stream accepted before the oldest notification kept is sent a list change, if it accepts one, and an update of every URI it follows, as after a reset. rmcp gives the two hooks nothing to pair them by, and one handler instance serves every request of a stdio connection, so the instance keeps the positions it noted in `PendingListens`: a registering stream replays from the oldest and retires the newest, and each stream still waiting keeps a position no later than its own acceptance. A clone starts with none; on stateless HTTP each listen request has an instance of its own.

rmcp gives a legacy session no identity and no close hook, but it keeps one handler instance per session and never clones it. The handler therefore keeps its session in a slot of its own, a `OnceLock` that a clone of the handler starts without, since each clone serves another session or a stateless request. `initialize`, which keeps rmcp's default handshake, registers the session with the hub, as does a first `resources/subscribe` in a lifecycle without one. The slot's registration removes the session from the hub when the handler instance is dropped, which rmcp does when the session ends.

`accepted_subscription_filter` keeps `resourcesListChanged` and the `resourceSubscriptions` URIs that match a template, and drops everything else: `toolsListChanged` and `promptsListChanged` never fire, since both lists are fixed per build, and an unknown URI would never be notified. The filter is the pure function `subscriptions::accepted_filter`. `resources/subscribe` refuses a URI outside the templates with the not-found error of a read; `resources/unsubscribe` accepts any URI.

### Event mapping

`EventFeed` is started once by the composition root and its signals go to an `EventRelay` in the server crate, which maps them onto the hub. `EventRelay::spawn(feed)` subscribes to the feed and relays from a task of its own until the feed stops; `relay(signal)` is the mapping of one signal. The relay is a pure mapping over the hub trait, so unit tests drive it with a mocked hub:

| Signal | Notifications |
|---|---|
| `place.created` | list_changed |
| `place.updated` | updated `location://places/{id}` |
| `place.deleted` | updated `location://places/{id}`, list_changed |
| `job.progress`, `job.failed`, `job.cancelled` | updated `location://jobs/{id}` |
| `job.completed` | updated `location://jobs/{id}` and `location://jobs/{id}/result` |
| `Reset` | list_changed, updated for every URI any listener subscribed to |
| `Connected`, `Disconnected` | none |

`Reset` covers a service reset, a lost resume point and a lagging feed: the client cannot know what it missed, so it refetches. After `Disconnected` the feed reconnects by itself; the gap, if any, arrives as `Reset`.

### Capabilities

`get_info` declares `resources` with `subscribe` and `listChanged`, and `completions`. The server never sends `list_changed` for a list that is fixed per build, so neither tools nor prompts declare it.

### Composition root

`cli.rs` starts the `EventFollower` with an `HttpEventConnector` on `[service] url` and the process's shutdown token, creates the `InMemorySubscriptionHub`, spawns the `EventRelay` on the follower, and builds the handler once with `LocationMcpServer::new(version, &service, &hub)`. Like the client, the follower opens no connection at startup: it connects in the background and retries while the service is down. `stdio::serve` and `http::router` take that handler instead of its parts, so the transports stay unaware of what the handler depends on; HTTP still clones it for each session and stateless request.

### Tests

- Unit: the URI parser and template matching; the completion matcher (prefix on id, prefix on name ignoring case, ordering, the 100 limit with `hasMore` and `total`); the event-to-notification mapping against a mocked hub; the hub's delivery rules, against mocked targets standing for sinks and peers: a failed or stalled listen stream dropped, a legacy session missing one notification only and still subscribing, a stalled recipient delaying no other, a notification still pending sent once, a change during its send sent again, a removed stream and a closed session whose tasks stop and release their targets, and the replay to a late stream, which gets what it accepts once each, nothing from before its position, and everything it accepts once the kept notifications no longer reach back.
- Integration, once per era over the in-process transport, the service and the feed mocked and the feed driven by the test:
	- list with pagination and an invalid cursor, templates, read of a place, a job and a result, not found, a result before completion, an unreachable service;
	- completion for the place id;
	- 2026-07-28: `listen` acknowledges first and leaves out the unmatched URIs, then a mocked event produces `updated`, `list_changed` and, for a reset, both; a raw client on a 64-byte pipe that stops reading has its stream ended with the `subscriptions/listen` result after the delivery timeout, under paused time, while another listener receives two notifications before that timeout; a place changed right after the handler notes the hub's position still reaches the stream;
	- legacy: `resources/subscribe` followed by an event, and `list_changed` to a session that subscribed to nothing.
- An HTTP-level check of a `subscriptions/listen` stream: the acknowledgement, then a notification tagged with the subscription id.
- An insta snapshot of `resources/templates/list`, at `tests/integration/snapshots/` next to the module that takes it, as the tool snapshot sits next to `tools/mod.rs`.

The integration tests serve the handler on a shared `InMemorySubscriptionHub` fed by an `EventRelay` over a `MockEventFeed` whose subscription is a channel the test sends signals into. rmcp acknowledges a listen stream before the handler adds it to the hub, so a test waits, with a deadline, until the hub follows the URI before it sends an event, and checks live delivery rather than the replay.

## Dependencies

No new crate. The server crate now names `futures` (`BoxFuture`), `thiserror`, `tokio` (the delivery timeout, `select!`, the tasks of the relay and the outboxes, and with its `sync` feature the `Notify` that wakes an outbox's task), `tokio-util` (the eviction token, and the drop guard that stops an outbox's task) and `tracing`, all from the workspace, and gains a `mocks` feature with an optional `mockall`, which its own test targets enable, as `location-client` does.

## Risks

- [A client that never reads delays the others, or makes the relay fall behind the event feed] → each recipient's notifications go through an outbox and a task of its own, which coalesce what is pending, so the hub and the relay never wait for a client; a listen stream whose send fails or times out is dropped. A legacy session stays until it closes, so one that never reads delays only its own notifications, by one timeout per send.
- [An event between the acknowledgement of a listen stream and its registration in the hub is lost] → the stream replays from the position noted before the acknowledgement; one accepted more than 64 notifications earlier is told of every change it accepts.
- [Completion scans at most 1,000 places, so a prefix of a later place finds nothing] → the cap bounds the service calls; the resource list itself stays complete.
- [Every handler clone could register its own session] → the hub is the only holder of listeners and sessions, created once by the composition root.
