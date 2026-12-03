# mcp-resources Specification

## Purpose
Places and batch jobs as MCP resources: places listed and readable, jobs and their results readable through templates, completion of place ids, links from tool results, and change notifications to clients of both protocol eras.

## Requirements

### Requirement: Place resources

The server SHALL list every saved place as a resource `location://places/{id}` with `application/json` as its MIME type, the place name as `name` and `title`, the place's description, or when it has none its coordinates in words, as `description`, and the place's `updatedAt` as `annotations.lastModified`. Reading the URI SHALL return the place's JSON representation as one text content.

#### Scenario: Listed

- **WHEN** a client calls `resources/list` and the service holds a place named "Louvre"
- **THEN** the result contains a resource with the place's URI, the name "Louvre", the MIME type `application/json` and `annotations.lastModified` equal to the place's `updatedAt`

#### Scenario: Read

- **WHEN** a client reads `location://places/{id}` of an existing place
- **THEN** the result holds one `application/json` text content that parses to the place with the same `id` and `name`

### Requirement: Resource pagination

`resources/list` SHALL return at most 50 places per page and a `nextCursor` when more follow, and SHALL answer an invalid `cursor` with a `-32602` error.

#### Scenario: Next page

- **WHEN** the service holds 60 places and a client lists resources, then lists again with the `nextCursor`
- **THEN** the pages hold 50 and 10 resources, without repeats

#### Scenario: Invalid cursor

- **WHEN** a client lists resources with a cursor the service cannot decode
- **THEN** the server answers `-32602`

### Requirement: Resource templates

`resources/templates/list` SHALL list the templates `location://places/{id}`, `location://jobs/{id}` and `location://jobs/{id}/result`, all `application/json`.

#### Scenario: Three templates

- **WHEN** a client calls `resources/templates/list`
- **THEN** the result holds exactly those three templates

### Requirement: Job resources

Reading `location://jobs/{id}` SHALL return the job's status and progress as the service reports them, and reading `location://jobs/{id}/result` SHALL return the converted points of a completed job.

#### Scenario: Job status

- **WHEN** a client reads `location://jobs/{id}` of a running job
- **THEN** the content shows the status `running` and the counts `processed` and `total`

#### Scenario: Job result

- **WHEN** a client reads `location://jobs/{id}/result` of a completed job
- **THEN** the content holds the job's converted points

#### Scenario: Result before completion

- **WHEN** a client reads `location://jobs/{id}/result` of a job that is still running
- **THEN** the server answers `-32602` with a message naming the job's status

### Requirement: Resource read errors

The server SHALL answer a read of an unknown place or job, or of a malformed or unsupported URI, with a `-32602` error whose `data.uri` is the requested URI, which clients of earlier revisions receive as `-32002`; and SHALL answer a read or a listing while the service is unreachable with a `-32603` error and a fixed message that carries no URL or internals.

#### Scenario: Unknown place

- **WHEN** a client reads `location://places/{id}` of a place that does not exist
- **THEN** the server answers `-32602` with `data.uri` equal to the URI

#### Scenario: Malformed URI

- **WHEN** a client reads `location://nowhere/1`
- **THEN** the server answers `-32602` with `data.uri` equal to the URI

#### Scenario: Service down

- **WHEN** a client reads a place while the service is unreachable
- **THEN** the server answers `-32603` and the message names neither a host nor a port

### Requirement: Resource cache hints

For 2026-07-28 clients the server SHALL mark `resources/list` results and the reads of places and jobs with `ttlMs` 0, and `resources/templates/list` results and the read of the map view `ui://location-mcp/map` with `ttlMs` 300000, all with scope `public`.

#### Scenario: Live data

- **WHEN** a 2026-07-28 client reads a place
- **THEN** the result carries `ttlMs` 0 and `cacheScope` `public`

#### Scenario: Templates

- **WHEN** a 2026-07-28 client calls `resources/templates/list`
- **THEN** the result carries `ttlMs` 300000 and `cacheScope` `public`

#### Scenario: Map view

- **WHEN** a 2026-07-28 client reads `ui://location-mcp/map`
- **THEN** the result carries `ttlMs` 300000 and `cacheScope` `public`

### Requirement: Place id completion

The server SHALL declare the `completions` capability and answer `completion/complete` for the resource reference `location://places/{id}` and the argument `id` with the ids of the places whose id, or whose name compared without regard to letter case, starts with the typed value, sorted by name, at most 100, with `hasMore` and `total` when more match. It SHALL consider at most 1,000 places, and SHALL answer any other reference or argument with no values.

#### Scenario: Prefix of a name

- **WHEN** a client completes `id` with the value "lou" and a place named "Louvre" exists
- **THEN** the values include that place's id

#### Scenario: Prefix of an id

- **WHEN** a client completes `id` with the first characters of a place's id
- **THEN** the values include that place's id

#### Scenario: More than 100 matches

- **WHEN** 150 places match the typed value
- **THEN** the result holds 100 values with `hasMore` true and `total` 150

#### Scenario: Job ids

- **WHEN** a client completes the `id` of `location://jobs/{id}`
- **THEN** the result holds no values

### Requirement: Resource links in place tool results

The results of `create_place`, `update_place`, `list_places` and `find_nearby_places` SHALL carry one `resource_link` content item per place they return, with the URI `location://places/{id}`, the place name and the MIME type `application/json`, next to the structured content.

#### Scenario: Created place

- **WHEN** a client calls `create_place`
- **THEN** the result holds a `resource_link` to `location://places/{id}` of the new place

#### Scenario: Page of places

- **WHEN** a client calls `list_places` and three places are returned
- **THEN** the result holds three `resource_link` items, one per place

### Requirement: Resource capabilities

The server SHALL declare the `resources` capability with `subscribe` and `listChanged` true.

#### Scenario: Declared

- **WHEN** a client connects, in either era
- **THEN** the server's capabilities show `resources` with `subscribe` and `listChanged` true, and `completions`

### Requirement: Subscriptions for 2026-07-28 clients

For 2026-07-28 clients the server SHALL honor `subscriptions/listen` for `resourcesListChanged` and for `resourceSubscriptions` whose URIs match a template, SHALL acknowledge only that subset and SHALL tag every notification with the subscription id. It SHALL keep the stream until the client cancels or disconnects, or until a notification is not delivered within the per-listener send timeout; then it SHALL drop the listener and end the stream with the `subscriptions/listen` result.

#### Scenario: Acknowledgement

- **WHEN** a client listens for `resourcesListChanged`, `toolsListChanged` and the URIs `location://places/{id}` and `file:///etc/hosts`
- **THEN** the first message is an acknowledgement naming `resourcesListChanged` and the place URI only

#### Scenario: Updated place

- **WHEN** a client listens for a place's URI and the place is updated in the service
- **THEN** the client receives `notifications/resources/updated` for that URI, tagged with its subscription id

#### Scenario: Several listeners

- **WHEN** two clients listen for the same URI and its resource changes
- **THEN** both receive the notification

#### Scenario: Cancelled

- **WHEN** a client cancels its listen stream and the resource then changes
- **THEN** the client receives no further notification

#### Scenario: Stalled listener

- **WHEN** a listener does not accept a notification within the send timeout
- **THEN** its stream ends with the `subscriptions/listen` result, and the other listeners keep receiving notifications

#### Scenario: Change during the acknowledgement

- **WHEN** a place a client listens for is updated while the server acknowledges the stream
- **THEN** the client receives `notifications/resources/updated` for that URI after the acknowledgement

### Requirement: Subscriptions for earlier revisions

For clients of earlier revisions the server SHALL support `resources/subscribe` and `resources/unsubscribe` per session, SHALL send `notifications/resources/updated` for the URIs a session subscribed to, and SHALL send `notifications/resources/list_changed` to every session. It SHALL stop sending to a session that is closed.

#### Scenario: Subscribed

- **WHEN** a legacy client subscribes to a place's URI and the place is updated
- **THEN** the client receives `notifications/resources/updated` for that URI

#### Scenario: Not subscribed

- **WHEN** a legacy client has subscribed to nothing and a place is created
- **THEN** the client receives `notifications/resources/list_changed` and no `updated`

#### Scenario: Unsubscribed

- **WHEN** a legacy client unsubscribes from a place's URI and the place is updated
- **THEN** the client receives no `updated` for it

#### Scenario: Missed notification

- **WHEN** a legacy session does not accept a notification within the send timeout
- **THEN** it still receives the next notification, and its subscriptions remain

### Requirement: Delivery to each client

The server SHALL send each client's notifications from a queue of its own, in order and one at a time, so that a client slow to take them delays no other. A notification still waiting for a client SHALL NOT be queued for it again, so that changes to a URI, or to the list, while its notification waits reach the client as one.

#### Scenario: Slow client

- **WHEN** one client stops taking notifications, and a place another client follows is updated
- **THEN** the other client receives the update without waiting for the first

#### Scenario: Changes while behind

- **WHEN** a place changes three times while a client's update for it is still waiting
- **THEN** the client receives one update for that place

### Requirement: Change notifications from service events

The server SHALL derive notifications from the service's events: a created place is a list change; an updated place changes its URI; a deleted place changes its URI and the list; job progress, completion, failure and cancellation change `location://jobs/{id}`, and a completed job also changes `location://jobs/{id}/result`; after the event feed signals a reset, the list changes and every subscribed URI is reported as updated.

#### Scenario: Created

- **WHEN** a place is created in the service
- **THEN** subscribed clients receive a resource list change

#### Scenario: Deleted

- **WHEN** a place is deleted in the service
- **THEN** clients subscribed to its URI receive an update for it, and every subscribed client receives a list change

#### Scenario: Job completed

- **WHEN** a job completes in the service
- **THEN** clients subscribed to `location://jobs/{id}` and to `location://jobs/{id}/result` each receive an update

#### Scenario: Reset

- **WHEN** the event feed signals a reset
- **THEN** clients receive a list change and an update for each URI they subscribed to

#### Scenario: Update before the feed connects

- **WHEN** a client subscribes to a place's URI before the event feed first connects, and the place is updated meanwhile
- **THEN** the client receives an update for that URI once the feed connects
