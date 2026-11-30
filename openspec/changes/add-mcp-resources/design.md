## Context

The tools of `add-mcp-tools` return places and the batch changes create jobs; this change lets a host address them by URI. The umbrella (`mcp-server`) fixes the resource names, the error policy and the caching hints. rmcp has no URI-template matcher, no fan-out for `subscriptions/listen`, and builds a handler per request on stateless HTTP, so the subscription state lives in one shared component.

## Decisions

### URIs

A small parser in the server crate turns a URI into `ResourceUri::Place(id)`, `Job(id)` or `JobResult(id)`, and builds URIs from ids. It accepts exactly the three templates: the `location` scheme, host `places` or `jobs`, a UUID id, and for jobs an optional `/result` segment. Anything else is a malformed URI. The parser also tells a subscription whether a URI matches a template, so `resources/subscribe` and `subscriptions/listen` honor the same set.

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

### Caching

`resources/list` and `resources/read` carry `ttlMs` 0, `resources/templates/list` carries 300000, all `public`, set through rmcp's hooks for 2026-07-28 results; legacy clients get none, as rmcp strips them.

### Completion

`complete` answers for `ref/resource` with the URI `location://places/{id}` and the argument `id`; anything else gets an empty completion. The matcher is a pure function over a slice of places: a place matches when its id, or its name compared case-insensitively, starts with the typed value. Matches are sorted by name and then id, the first 100 become the values, and `total` and `hasMore` are set when more match. The values are the ids, which is what a resource URI needs.

The handler fills the slice by paging through the service up to 1,000 places (a constant); beyond that, completion matches only among those places. The matcher is the helper that `add-mcp-prompts` reuses for place arguments. Job ids get no completion, since jobs cannot be listed.

### Resource links

A helper in the server crate builds a `resource_link` content item for a place: its URI, its name, `application/json`, and the same description as in the listing. The four place tools append one item per place to their content, after the text copy of the structured content. `create_place` and `update_place` link the one place, `list_places` every place of the page, and `find_nearby_places` every place found. `delete_place` links nothing, since the place is gone.

### The subscription hub

`SubscriptionHub` is a trait in the server crate with one in-memory implementation, shared behind an `Arc` by every handler clone and registered in the composition root. It holds two kinds of listeners:

- **Listeners of 2026-07-28**, each with the `SubscriptionSink` rmcp provides and the filter the server accepted. `listen` registers the sink, waits for `context.cancelled()`, and removes it.
- **Legacy sessions**, each with its `Peer` and the URIs it subscribed to. A session registers when it initializes, and is dropped when a send to it fails or its session closes. `resources/subscribe` and `resources/unsubscribe` change its URIs.

The hub exposes `list_changed()` and `updated(uri)`, which deliver to every matching listener: a 2026-07-28 sink only gets what its filter accepted (rmcp's sink filters and tags the notifications with the subscription id), a legacy session gets `notifications/resources/list_changed` always, and `notifications/resources/updated` only for URIs it subscribed to. A failed send removes that listener and does not stop the others.

`accepted_subscription_filter` keeps `resourcesListChanged` and the `resourceSubscriptions` URIs that match a template, and drops everything else: `toolsListChanged` and `promptsListChanged` never fire, since both lists are fixed per build, and an unknown URI would never be notified.

### Event mapping

`EventFeed` is started once by the composition root and its signals go to an `EventRelay` in the server crate, which maps them onto the hub. The relay is a pure mapping over the hub trait, so unit tests drive it with a mocked hub:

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

### Tests

- Unit: the URI parser and template matching; the completion matcher (prefix on id, prefix on name ignoring case, ordering, the 100 limit with `hasMore` and `total`); the event-to-notification mapping against a mocked hub; the hub's delivery rules against fake sinks and peers.
- Integration, once per era over the in-process transport, the service and the feed mocked and the feed driven by the test:
	- list with pagination and an invalid cursor, templates, read of a place, a job and a result, not found, a result before completion, an unreachable service;
	- completion for the place id;
	- 2026-07-28: `listen` acknowledges first and leaves out the unmatched URIs, then a mocked event produces `updated`, `list_changed` and, for a reset, both;
	- legacy: `resources/subscribe` followed by an event, and `list_changed` to a session that subscribed to nothing.
- An HTTP-level check of a `subscriptions/listen` stream: the acknowledgement, then a notification tagged with the subscription id.
- An insta snapshot of `resources/templates/list`.

## Risks

- [A listener that never reads blocks the hub] → the hub sends from the relay's task with a per-listener timeout and drops a listener whose send fails or times out.
- [Completion scans at most 1,000 places, so a prefix of a later place finds nothing] → the cap bounds the service calls; the resource list itself stays complete.
- [Every handler clone could register its own session] → the hub is the only holder of listeners and sessions, created once by the composition root.
