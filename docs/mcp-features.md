# MCP features

What Location MCP offers over MCP, feature by feature, for each protocol era and for clients that lack a capability. How it is built is in [architecture.md](architecture.md); how to connect a host is in [client-setup.md](client-setup.md); what to ask is in [prompt-examples.md](prompt-examples.md).

The server targets protocol revision 2026-07-28 and keeps clients of 2025-11-25 working. It declares `tools`, `resources` (with `subscribe` and `listChanged`), `prompts`, `completions`, the Tasks extension (`io.modelcontextprotocol/tasks`) and the MCP Apps extension (`io.modelcontextprotocol/ui`), and `logging` to clients of 2025-11-25 only. The tool and prompt lists are fixed per build, so neither declares `listChanged`. The server also sends instructions on the conventions (WGS 84, degrees, meters) and on which tool to use for what.

## The features at a glance

| Feature                                           | 2026-07-28 client                                                                     | 2025-11-25 client                                                       | Client lacks the capability                                                          |
| ------------------------------------------------- | ------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- | ------------------------------------------------------------------------------------ |
| [Tools](#tools)                                   | 11 tools                                                                              | The same 11, and `describe_place` for a client that declared sampling   | None needed: tools are the base of everything else                                   |
| [Resources](#resources)                           | Places, jobs and their results; listing and templates carry cache hints               | The same, without cache hints; an unknown resource is `-32002`          | The tools return the same data; their results link to the resources                  |
| [Change notifications](#change-notifications)     | `subscriptions/listen` stream                                                         | `resources/subscribe` per session                                       | The client reads again when it needs fresh data                                      |
| [Completion](#completion)                         | Place ids, frames, radii and files                                                    | The same                                                                | The user types ids and paths; `list_places` finds the ids                            |
| [Batch conversions](#batch-conversions)           | A task when the client declares the Tasks extension, otherwise the call with progress | The call, with progress notifications                                   | The call returns when the job ends                                                   |
| [Prompts](#prompts)                               | `convert-file`, `explore-place`, `compare-places`                                     | The same                                                                | Ask for the same in words                                                            |
| [Questions to the user](#questions-to-the-user)   | `input_required` result with a sealed `requestState`                                  | `elicitation/create` during the call                                    | The ENU origin is an error naming `origin`; a deletion goes ahead without a question |
| [Logging](#deprecated-features)                   | Not offered                                                                           | `notifications/message`                                                 | No log messages; the server writes its logs to stderr                                |
| [Sampling](#deprecated-features)                  | Not offered                                                                           | `describe_place`, listed only to a client that declared sampling        | The tool does not exist                                                              |
| [Roots](#deprecated-features)                     | Not used                                                                              | `convert_file` also reads the files inside the client's `file://` roots | Only the server's `[files] roots`                                                    |
| [The map view](#the-map-view)                     | `ui://location-mcp/map`, named in the tools' metadata                                 | The same                                                                | The same text and structured results as before                                       |
| [Errors and cache hints](#errors-and-cache-hints) | Tool failures as `isError` results; `ttlMs` and `cacheScope` on listings and reads    | The same errors; no cache hints                                         | Not applicable                                                                       |

## Tools

Eleven tools, and `describe_place` for clients of 2025-11-25 that declared sampling. None touches anything beyond the location service and the allowed files, so every tool is closed-world (`openWorldHint` false). Every tool except `describe_place` names the map view in its metadata, as [The map view](#the-map-view) describes. The annotations below are the ones the tool listing carries, which the snapshot test pins:

| Tool                  | What it does                                                                                                               | Read-only | Destructive | Idempotent |
| --------------------- | -------------------------------------------------------------------------------------------------------------------------- | --------- | ----------- | ---------- |
| `convert_coordinates` | Converts one point between `llh`, `ecef` and `enu`; `enu` needs an origin.                                                 | yes       | no          | yes        |
| `measure_distance`    | The distance between two points by `geodesic` (the default), `haversine` or `chord`, with azimuths where defined.          | yes       | no          | yes        |
| `find_destination`    | The point reached from an origin along a geodesic, given an azimuth and a distance, and the final azimuth.                 | yes       | no          | yes        |
| `measure_area`        | The area and perimeter of a polygon of at least three vertices with geodesic edges.                                        | yes       | no          | yes        |
| `list_places`         | The saved places in creation order, a page at a time with `nextCursor`.                                                    | yes       | no          | yes        |
| `find_nearby_places`  | The saved places within a radius of a point, nearest first, each with its geodesic distance.                               | yes       | no          | yes        |
| `create_place`        | Saves a place; names are unique regardless of case.                                                                        | no        | no          | no         |
| `update_place`        | Changes a place; members left out keep their values.                                                                       | no        | yes         | yes        |
| `delete_place`        | Deletes a place once the user confirms where the client can ask.                                                           | no        | yes         | yes        |
| `convert_points`      | Converts many points as one batch job. See [Batch conversions](#batch-conversions).                                        | no        | no          | no         |
| `convert_file`        | Converts the points of a CSV or GeoJSON file as one batch job.                                                             | no        | no          | no         |
| `describe_place`      | Asks the client's model for a description of a saved place and stores it. See [Deprecated features](#deprecated-features). | no        | yes         | no         |

`convert_points` and `convert_file` are not read-only, because each call creates a job in the service. Every tool has a title, an input schema that refuses unknown members, and an output schema; a result carries its structured content and the same content as text.

Where to see it: in Claude Code, `/mcp` lists both servers with their tools, and a prompt such as "Convert latitude 48.8584, longitude 2.2945 to ECEF" calls one ([prompt-examples.md](prompt-examples.md#tools)). In the demo host, `tools` lists them with their annotations and `call <tool> <json>` runs one; see [demo-host.md](demo-host.md#commands).

## Resources

Places and batch jobs are resources, all `application/json`; each read answers one text content with the service's JSON of the place, the job or the job's converted points:

| URI                           | Listed by `resources/list` | What it holds                                        |
| ----------------------------- | -------------------------- | ---------------------------------------------------- |
| `location://places/{id}`      | yes, 50 per page           | A saved place.                                       |
| `location://jobs/{id}`        | no, a template only        | A batch job: status, frames, `processed` of `total`. |
| `location://jobs/{id}/result` | no, a template only        | The converted points of a completed job.             |

`resources/templates/list` lists the three templates. A listed place has the place name as `name` and `title`, its description, or its coordinates in words when it has none, and its `updatedAt` as `annotations.lastModified`; `nextCursor` continues the listing. Ids are UUIDs in the lowercase form the service writes.

The results of `create_place`, `update_place`, `list_places` and `find_nearby_places` carry a `resource_link` to each place they return, after the text copy of the structured content.

Errors:

- An unknown place or job, or a URI that matches no template, is `-32602` with the URI in `data.uri`; clients of 2025-11-25 receive it as `-32002`.
- The result of a job that has not completed is `-32602` naming the job's status.
- A cursor the service cannot decode is `-32602`.
- While the service is unreachable, listings and reads answer `-32603` with "The location service is unavailable. Try again shortly."

The map view's document is a resource too, `ui://location-mcp/map`, which `resources/list` does not list; see [The map view](#the-map-view).

Where to see it: Claude Code offers the listed places as `@` mentions and lets the model list and read resources. It documents no support for resource templates. In the demo host, `resources`, `templates` and `read <uri>` send the requests, and a read of an unknown place prints the error:

```text
location-demo> read location://places/00000000-0000-0000-0000-000000000000
error -32602: No place with id `00000000-0000-0000-0000-000000000000`.
```

On 2025-11-25 (`--protocol 2025-11-25`) the same read prints `error -32002`.

### Change notifications

The server follows the service's event stream, `/api/v1/events`, over one connection per process, and turns its events into notifications:

| Event                                         | Notifications                                                        |
| --------------------------------------------- | -------------------------------------------------------------------- |
| `place.created`                               | `notifications/resources/list_changed`                               |
| `place.updated`                               | `notifications/resources/updated` for `location://places/{id}`       |
| `place.deleted`                               | updated for `location://places/{id}`, then list_changed              |
| `job.progress`, `job.failed`, `job.cancelled` | updated for `location://jobs/{id}`                                   |
| `job.completed`                               | updated for `location://jobs/{id}` and `location://jobs/{id}/result` |
| `reset`, or a connection without an event id  | list_changed, then updated for every URI any client follows          |

The follower connects in the background and reconnects by itself, so the server starts and serves while the service is down. A connection without an event id, the first one included, carries only what happens after it opens, so it counts as a reset: a client that follows changes before the follower first connects misses none, and receives the reset's notifications once it does, also when nothing changed. How a host follows changes depends on its protocol era:

- **2026-07-28:** `subscriptions/listen` with `resourcesListChanged` and the `resourceSubscriptions` it wants. The first message acknowledges the part the server honors: `resourcesListChanged` and the URIs that match a template; `toolsListChanged` and `promptsListChanged` are left out, since both lists are fixed per build. Every notification carries the subscription id in `_meta`, and the stream misses no change after its acknowledgement: one that happens while the server acknowledges it is sent right after. Each stream is sent from a queue of its own, so a client slow to read delays no other, and a change still waiting there is not queued again: a place updated three times while its update waits arrives as one update. The stream lasts until the client cancels it or closes it; a stream that does not take a notification within 5 seconds is dropped and ends with the `subscriptions/listen` result, and the client listens again.
- **2025-11-25:** `resources/subscribe` and `resources/unsubscribe` per session, for the URIs that match a template. A session receives `notifications/resources/updated` for the URIs it subscribed to and `notifications/resources/list_changed` always, from its handshake until it closes. Its notifications wait in a queue of its own, as a stream's do, where a change still waiting is not queued again. A notification that a session fails to take within 5 seconds is lost for that session alone: it keeps its subscriptions and receives the next one, and no other client waits for it.

Where to see it: Claude Code documents no support for resource subscriptions. The demo host follows changes in both eras. In an interactive session, `subscribe <uri>` follows a resource and `unsubscribe <uri>` stops; a change prints as `changed: location://places/<id>`, and a change of the list as `changed: the resource list`. On 2026-07-28 the host listens from its connection on, with the list changes; on 2025-11-25 the server sends list changes from the handshake on. As one command, `subscribe <uri>` prints the changes until Ctrl+C and exits with status 0. The host does not read the resource on a change; `read` does that. See [prompt-examples.md](prompt-examples.md#change-notifications).

### Completion

`completion/complete` completes the `id` of `location://places/{id}`: the ids of the places whose id, or whose name regardless of case, starts with the typed text, sorted by name, at most 100 with `total` and `hasMore` when more match. It looks at the first 1,000 places only. Any other reference or argument, job ids included, completes to nothing. The completion of prompt arguments is described under [Prompts](#prompts).

Where to see it: Claude Code documents no argument completion. In the demo host, `complete <prompt or template> <argument> [<prefix>]` sends the request; a reference with `://` is a resource template.

## Batch conversions

Two tools convert many points as one batch job of the service:

- `convert_points`: `from`, `to`, `points` (at least one, each in the members of `from`, as the `point` of `convert_coordinates`) and `origin`.
- `convert_file`: `path`, `to`, and optionally `from` and `origin`. The file declares its frame; a `from` that differs is an error.

`origin`, an LLH point, is required when either frame is `enu`, the file's included. When the call gives none, the tools ask the user for it, as [Questions to the user](#questions-to-the-user) describes, before they create a job: before reading the file when the call names `enu` in `from` or `to`, and right after parsing it when only the file's columns reveal ENU.

How a call is answered depends on the client:

- **2026-07-28 with the Tasks extension** (`io.modelcontextprotocol/tasks` in its capabilities): the call answers at once with a task whose `taskId` is the job's id, `status` `working`, `statusMessage` "Queued", `ttlMs` null and `pollIntervalMs` from `[tasks] poll_interval_ms`. `tasks/get` reads the job: `working` with "Converted N of M points", "point" when M is 1, while it runs, then `completed` with the tool result, also for a failed job, whose result is an `isError` one; a cancelled job is `cancelled`. `tasks/cancel` cancels the job and leaves a finished one as it is; `tasks/update` changes nothing. An id that is no job's is `-32602`. The service keeps the jobs, so a task outlives a restart of the server.
- **Any other client**, 2025-11-25 or 2026-07-28 without the extension: the call answers when the job ends. While the job runs, a request with a progress token receives `notifications/progress` with `progress` the converted points, `total` the job's points and "Converted N of M points"; over Streamable HTTP they arrive on the request's own response stream, before the result. The server follows the job through the service's event stream, and reads the job every `[tasks] poll_interval_ms` while the stream is down or after it resets. Cancelling the call, with `notifications/cancelled` or by closing the HTTP response, cancels the job, even while a progress notification waits for a client that stopped reading; so does a failure of the service that ends the call while the job runs.

A completed job answers with the job and, for at most 100 points, the converted points as structured content; a text summary; and `resource_link` items to `location://jobs/{id}/result` and `location://jobs/{id}`. A larger result stays in the service and is read through the first link. A failed or cancelled job answers with an `isError` result and a link to the job.

`convert_file` reads only regular files inside `[files] roots`. A relative path is taken from the server's working directory; the path is canonicalized with every link resolved, so `..` segments and symbolic links cannot leave the roots. A file larger than `[files] max_bytes`, or with more points than `[files] max_points`, is refused. Errors name the problem, and for a path outside the roots the allowed directories, never where the path led.

- `.csv`: a header row whose names, trimmed and in any case, decide the frame: `latitude`, `longitude` and optionally `height` (0 when absent) for `llh`; `x`, `y`, `z` for `ecef`; `east`, `north`, `up` for `enu`. Other columns are ignored, columns of two frames are an error, and quoted fields follow RFC 4180. Blank lines are skipped; an error names the file's line and the column.
- `.geojson` and `.json`: RFC 7946 GeoJSON, a FeatureCollection, a Feature or a bare geometry. `Point` and `MultiPoint` positions are read in document order as `llh`, longitude first and the height third when given; any other geometry is an error naming the feature's index, and a position that is no pair or triple names the feature and, within a `MultiPoint`, the point, counted from 0.

A point that the service rejects is named the same way, after `path`: ``path: line 7: `latitude`: Too big: expected number to be <=90`` for a CSV file, and `feature 3` or `feature 10, point 1` instead of the line for GeoJSON; `convert_points` names it by its index, as `points[5].latitude`.

The samples in `samples/`, public facts and a synthetic grid:

| File                                                | Frame  | Points | What it holds                                                           |
| --------------------------------------------------- | ------ | ------ | ----------------------------------------------------------------------- |
| [`capitals.csv`](../samples/capitals.csv)           | `llh`  | 40     | Capital cities with `name`, `latitude`, `longitude` and `height`.       |
| [`capitals-ecef.csv`](../samples/capitals-ecef.csv) | `ecef` | 40     | The same cities in ECEF, converted once with the service's own geodesy. |
| [`landmarks.geojson`](../samples/landmarks.geojson) | `llh`  | 12     | Ten landmarks as `Point` features and one `MultiPoint` of two summits.  |
| [`grid-1000.csv`](../samples/grid-1000.csv)         | `llh`  | 1000   | A synthetic grid; about 20 seconds at the shipped 20 ms per point.      |

The native binary started from the repository root and the Compose container both resolve `samples/capitals.csv`: the local configuration allows `../samples` relative to its own directory, and Compose mounts `samples/` read-only at `/workspace/samples` with `/workspace` as the container's working directory. The container sees no other host directory.

Where to see it: in Claude Code, which negotiates 2026-07-28 and supports the Tasks extension, ask for a conversion of `samples/grid-1000.csv`: the footer shows one MCP task while the job runs, and `/tasks` lists it with its status message; stopping it there cancels the job. With `MCP_PROTOCOL_NEGOTIATION=legacy` the same request is one call that returns when the job ends. Claude Code documents no display of progress. The demo host shows both: on 2026-07-28 it declares the Tasks extension and follows the task, printing `task <id>: working, Queued` and then each status message that differs from the last, and on 2025-11-25 the call prints `progress 25/40: Converted 25 of 40 points` as each notification arrives. Ctrl+C during a call or a task cancels the job. See [demo-host.md](demo-host.md) and [prompt-examples.md](prompt-examples.md#batch-conversions).

## Prompts

Three prompts start common tasks from a host's prompt menu. Prompt arguments are single tokens, so places are given by id, which completion finds by name; the messages are the same in both protocol eras.

| Prompt           | Arguments                                              | What it asks the model to do                                                                                                                         |
| ---------------- | ------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| `convert-file`   | `path`, `to` (`llh`, `ecef` or `enu`)                  | Convert the file with `convert_file` and summarize the result: the point count, the extent and a few converted points.                               |
| `explore-place`  | `place` (an id), `radius` (meters, 10000 when omitted) | Find the saved places within the radius with `find_nearby_places` and describe them with their distances and bearings. The place is embedded.        |
| `compare-places` | `from`, `to` (ids)                                     | Measure the distance with the three methods of `measure_distance` and explain the differences. Both places are embedded as `location://places/{id}`. |

`prompts/get` reads each place through the service, which is also what embeds it. A missing argument, an unknown place, a `to` that is no frame and a `radius` that is not a number above 0 and at most 21,000,000 are `-32602` errors that name the argument; an unreachable service is `-32603` with a fixed message. `convert-file` does not open the file: `convert_file` checks the path when the model calls it. For 2026-07-28 clients `prompts/list` carries `ttlMs` 300000 and `cacheScope` `public`.

`completion/complete` completes `to` with the frames and `radius` with 1000, 5000, 10000 and 50000, and the place arguments with ids, matched by id or name as for `location://places/{id}`. It completes `path` with the `.csv`, `.geojson` and `.json` files under the `[files] roots` directories, at most 3 directory levels deep, as the path `convert_file` accepts: relative to the server's working directory when the file lies under it, absolute otherwise. Every completion is filtered by the typed prefix and holds at most 100 values.

In Claude Code the prompts are slash commands named after their server, listed as `/location:convert-file (MCP)` or `/location-stdio:convert-file (MCP)`. Typed or pasted, that whole name runs the prompt, `(MCP)` included, and so does `/mcp__location__convert-file`; without `(MCP)` it is an unknown command. The arguments follow, separated by whitespace, in the order the prompt lists them:

```text
/location:convert-file (MCP) samples/capitals.csv ecef
/mcp__location__convert-file samples/capitals.csv ecef
/location:explore-place (MCP) 0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90 5000
/location:compare-places (MCP) 0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90 0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91
```

Ask for `list_places` first to get ids. Claude Code documents no argument completion; the demo host shows it:

```text
location-demo> complete convert-file to e
ecef
enu
location-demo> complete convert-file path samples/
samples/capitals-ecef.csv
samples/capitals.csv
samples/grid-1000.csv
samples/landmarks.geojson
```

Where to see it: the slash commands in Claude Code; in the demo host, `prompts` lists them, `prompt <name> [<argument>=<value> ...]` gets one and `complete` completes its arguments. See [prompt-examples.md](prompt-examples.md#prompts-and-completion).

## Questions to the user

Two calls ask the user with a form, through form-mode elicitation:

- **The ENU origin.** `convert_coordinates`, `convert_points` and `convert_file`, called with `from` or `to` `enu` and no `origin`, ask for it: `latitude` (-90 to 90) and `longitude` (-180 to 180), both required, and `height`, 0 by default. The answer is the origin of the conversion. A decline, a cancel, or an answer that is no point in those ranges ends the call with an `isError` result naming `origin`, and the service is not called. The batch tools ask before they create a job, as [Batch conversions](#batch-conversions) describes.
- **The confirmation of a deletion.** `delete_place` reads the place, then asks with one boolean, `confirm`, false by default, and a message naming the place and its coordinates. `confirm` true deletes the place and answers `deleted` true with the place as it was; any other answer deletes nothing and answers `deleted` false with the place as it is, which is no error. An unknown id is an `isError` result naming it, without a question.

How the server asks depends on the client:

| Client                                    | How it is asked                                                                                                                                                                                                           |
| ----------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 2026-07-28, declares `elicitation`        | The call answers `input_required` with one `elicitation/create` request, under the key `origin` or `confirm`, and a sealed `requestState`. The client retries the call with the state and the answer in `inputResponses`. |
| 2025-11-25, declares `elicitation`        | An `elicitation/create` request during the call. Cancelling the call ends the question, and nothing changes.                                                                                                              |
| Declares no elicitation, or URL mode only | Not asked: the origin error, and the deletion without a question, the host's tool approval and the tool's destructive annotation standing in.                                                                             |

A `requestState` is signed with HMAC-SHA256 and holds only the question's name. It opens for 10 minutes, and only for a retry of the same tool with the same arguments; a retry whose state is missing, altered, expired or sealed for another call is asked again, not failed. A batch of a 2026-07-28 client with the Tasks extension gets its task only once the answer is in. The `[request_state]` section of [Configuration](development.md#configuration) sets the key.

Where to see it: Claude Code shows each question as a dialog in the terminal, in both protocol eras. Ask, for example, "Convert latitude 48.8606, longitude 2.3376 to ENU" without naming an origin, or for the deletion of a saved place. The demo host asks the same questions on its terminal, in both eras, and its answers can come from a pipe; see [Questions](demo-host.md#questions) and [prompt-examples.md](prompt-examples.md#questions-to-the-user).

## Deprecated features

MCP 2026-07-28 deprecates logging, sampling and roots through SEP-2577: they still work, but new implementations should not adopt them. The server offers them only to clients that negotiate an earlier revision, 2025-11-25 included, and nothing on the 2026-07-28 path depends on them. A 2026-07-28 client is not offered `describe_place`, finds no `logging` in `server/discover`, receives no log message whatever `io.modelcontextprotocol/logLevel` its `_meta` carries, and is never asked for its roots.

| Feature  | What it does here, for 2025-11-25 clients                                                 | The migration SEP-2577 recommends                              |
| -------- | ----------------------------------------------------------------------------------------- | -------------------------------------------------------------- |
| Logging  | `notifications/message` from the logger `location-mcp`, at the level each session sets.   | stderr, where the server already writes its structured logs.   |
| Sampling | `describe_place` asks the client's model for a one-sentence description of a saved place. | Calling a model API directly.                                  |
| Roots    | `convert_file` also reads the files inside the `file://` roots the client declares.       | Tool parameters or server configuration: here `[files] roots`. |

**Logging.** `initialize` declares `logging`. `logging/setLevel` sets the level of the session, `info` until the client sets one, and the session receives no message below it:

- `debug`: each tool call, with the size of its arguments in bytes.
- `info`: a batch job of the session's call, when it is submitted with its point count, and when it ends with how and after how many milliseconds; a place that the session's call creates, updates or deletes.
- `warning`: the service unreachable during the session's call; and, to every legacy session, the service's event stream disconnecting or connecting. Such a warning waits in the session's queue with its notifications, and one still waiting gives way to the next, so a session that falls behind learns where the stream stands.

No message carries the arguments or the results of a call.

**Sampling.** `describe_place` takes the `id` of a saved place and is listed only to a client that declared `sampling`; for any other client it does not exist, and a call is an unknown tool. It reads the place, sends `sampling/createMessage` with a system prompt asking for one factual sentence as a gazetteer would give it, the place as JSON in one user message, and a limit of 200 tokens, then stores the trimmed text as the place's description and returns the updated place. A refusal, an answer without text, and a text the service rejects store nothing and end in an `isError` result. It is not read-only, destructive, not idempotent and closed-world.

**Roots.** For a client that declared `roots`, `convert_file` sends `roots/list` on its first call of the session and keeps the answer until the client sends `notifications/roots/list_changed`. The local directories of the `file://` roots are allowed next to `[files] roots`, with the same checks: canonicalization with every link resolved, containment, a regular file, the limits. Roots of other schemes and directories that do not exist are ignored, and a client that does not answer within 10 seconds has no roots for that call. Calls do not wait for each other's request, and a call cancelled while the client answers stops at once, without reading its file or creating a job. The completion of the `path` argument of `convert-file` keeps to `[files] roots`.

A client's roots are paths of its machine. The Compose container sees none of them, so they widen only the native binary for stdio hosts.

The integration tests drive all three through an rmcp client in both protocol eras, and the demo host shows them on 2025-11-25. Another host on 2025-11-25 that supports them shows them too. Claude Code, started with `MCP_PROTOCOL_NEGOTIATION=legacy`, documents roots only: it answers `roots/list` with its launch directory and the added directories, so `location-stdio` converts coordinate files below them. Its documentation says nothing of sampling or logging.

Where to see it: in the demo host with `--protocol 2025-11-25`. Log messages print as they arrive, as `log info location-mcp: "A place was created."`, and `level <level>` sends `logging/setLevel`; on 2026-07-28 `level` prints that logging is offered on 2025-11-25 only. `call describe_place {"id":"<id>"}` shows the sampling request, and the user types the reply. Over stdio the demo host declares its repository as a root, so `convert_file` reads the files below it. See [demo-host.md](demo-host.md#what-each-era-shows) and [prompt-examples.md](prompt-examples.md#deprecated-features).

## The map view

The server ships an MCP Apps view, a Leaflet map in one HTML document at `ui://location-mcp/map`. The document is built from `service/apps/map-view` and embedded in the binary at compile time; `resources/read` of the URI returns it with the MIME type `text/html;profile=mcp-app`, and the URI is not listed by `resources/list`. The tools that name it in their metadata open it with their results in a host that renders MCP Apps:

- The place tools, `list_places`, `find_nearby_places`, `create_place`, `update_place` and `delete_place`: each place as a marker labeled with its name, its coordinates, height, description and tags in its popup. A nearby search also draws its point and its radius as a geodesic circle, with each place's distance; a deleted place is drawn hollow.
- The measurement tools: `measure_distance` draws both points and the geodesic between them, labeled with the distance and its method, the azimuths in the popups of the ends; `find_destination` the origin, the destination and the geodesic from one to the other, with the distance and both azimuths; `measure_area` the polygon through the vertices with geodesic edges, labeled with the area and the perimeter. Paths are drawn along the geodesic, densified, and cross the antimeridian the short way.
- The conversion tools, `convert_coordinates`, `convert_points` and `convert_file`: each point where it lies, placed by its LLH side, or by its ECEF or ENU side converted in the view, an ENU point around the origin of the call or of the batch job, which is drawn as well. A popup gives the point in the frames the call carries. A batch of more than 100 points carries no points in its result: the view reads them from `location://jobs/{id}/result` through the host, when the host relays resource reads, and otherwise names that URI.

The view also asks its host for more, where the host announces it:

- A click on the map outside any shape opens a popup with "Places near here": the view calls `find_nearby_places` through the host, with the radius that reaches the farthest corner of the visible map, and draws the answer; "Back" returns to the first drawing.
- A click on a shape selects it, and the view tells the model about it with `ui/update-model-context`, so that a next prompt can refer to "this place".
- When the host offers full screen, a control switches to it and back.
- "OpenStreetMap" in the attribution opens its copyright page through the host.

MCPJam Inspector announces all four.

A host without MCP Apps ignores the metadata and receives the same text and structured results as before.

Hosts that render MCP Apps and reach a local server include MCPJam Inspector, the basic-host of the MCP Apps extension and VS Code with Copilot Chat. Claude Code does not render MCP Apps. The map is verified in MCPJam Inspector 3.27, which connects with the initialize handshake of 2025-11-25.

The map loads its tiles from OpenStreetMap inside the host's sandbox, so OpenStreetMap learns which area is viewed. The view's `_meta.ui.csp` declares that domain and no other. A land outline bundled in the view stays on screen when the tiles do not load, for example in a host that blocks them.

Where to see it: in MCPJam Inspector, whose steps and limits are in [client-setup.md](client-setup.md#mcpjam-inspector-the-map-view). Claude Code shows the tools' ordinary results only. The demo host cannot render the view and declares no MCP Apps support; `read ui://location-mcp/map` shows that the server serves it, as its MIME type and size:

```text
location-demo> read ui://location-mcp/map
text/html;profile=mcp-app, 621112 bytes
```

## Errors and cache hints

**Tool failures** are results with `isError`, and their text never carries URLs, status lines or internals:

- The service's validation problems become one line per invalid argument.
- Its 404 and 409 problems become a sentence naming the place or job.
- An unreachable service becomes a fixed message: "The location service is unavailable. Try again shortly." The server starts without the service, and the next call after the service comes up succeeds.
- Arguments that do not match a tool's input schema are `isError` results too, naming the member, so a model can correct its call.

**Protocol errors** stay protocol errors: an unknown tool, an unknown resource (`-32602`, which clients of 2025-11-25 receive as `-32002`) and an invalid prompt argument. When the service is unreachable during a resource read, a listing or a prompt, the error is `-32603` with a fixed message.

**Cache hints**, for clients of 2026-07-28 only. The results of `server/discover`, `tools/list`, `prompts/list` and `resources/templates/list` change only with the build, so they carry `ttlMs` 300000, and so does the read of the map view's document. `resources/list` and the reads of places and jobs describe live data and carry `ttlMs` 0. Every `cacheScope` is `public`, since nothing differs between clients. Clients of 2025-11-25 receive none.

Where to see it: errors print in the demo host as in [demo-host.md](demo-host.md#commands) and in Claude Code as a failed tool call with the sentence the server gave. The hosts shown here display no cache hints; the integration tests assert them.
