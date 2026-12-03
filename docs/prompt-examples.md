# Prompt examples

What to ask Location MCP, feature by feature, and what the server does in response. Each example gives the prompt, the protocol era where it matters, the requests it leads to and what the user sees. The reference of each feature is in [mcp-features.md](mcp-features.md); how to connect Claude Code and the demo host is in [client-setup.md](client-setup.md).

## Conventions

- **Claude Code prompts** are natural language, typed at Claude Code's prompt, started from the repository root. Claude Code negotiates 2026-07-28; `MCP_PROTOCOL_NEGOTIATION=legacy claude` negotiates 2025-11-25. An example names an era only where the outcome differs.
- **The tool calls** an example leads to are the ones the model is expected to make. The model chooses, so a call can differ in its details; the server's behavior for each call does not.
- **Demo host commands** stand for what Claude Code does not show: sampling, logging, completion, resource subscriptions and progress. They are typed at the demo host's prompt, `location-demo> `, started as in [demo-host.md](demo-host.md#starting-it):

```bash
deploy/location-demo --config deploy/location-demo.local.toml --transport stdio
deploy/location-demo --config deploy/location-demo.local.toml --transport http --protocol 2025-11-25
```

The stack is up for every example (`scripts/up.sh`), and `deploy/` is built for the stdio ones (`scripts/build.sh`). Place ids are UUIDs; `<id>` stands for one that `list_places` or `create_place` returned.

## Tools

**Convert one point.**

- Prompt: "Convert latitude 48.8584, longitude 2.2945 to ECEF."
- Requests: `tools/call` `convert_coordinates` with `from` `llh`, `to` `ecef` and the point.
- Seen: the ECEF coordinates in meters, as x, y and z. The result carries the point as structured content and as text.

**Measure a distance.**

- Prompt: "How far is the Eiffel Tower from Big Ben, and in which direction?"
- Requests: `measure_distance` with the two points; the method is `geodesic` unless the prompt names another.
- Seen: the distance in meters and the initial and final azimuths, in degrees clockwise from true north. In the demo host the same call prints the result's JSON:

```text
location-demo> call measure_distance {"from":{"latitude":48.8584,"longitude":2.2945},"to":{"latitude":51.5007,"longitude":-0.1246}}
{"distance":340894.81613018847,"finalAzimuth":328.61314053899787,"initialAzimuth":330.4717508114143,"method":"geodesic"}
```

- Ask for "the same distance by haversine and by chord" and the model calls the tool once per method; the three differ, and the [`compare-places`](#prompts-and-completion) prompt asks for exactly that.

**Find a destination and measure an area.**

- Prompts: "Where do I end up if I travel 100 km from the Louvre at azimuth 90?" and "What is the area of the triangle between (0, 0), (0, 1) and (1, 0)?"
- Requests: `find_destination` with an origin, an azimuth and a distance; `measure_area` with the three vertices.
- Seen: the destination point and the final azimuth; the area in square meters and the perimeter in meters. The triangle gives, in the demo host:

```text
$ deploy/location-demo --config deploy/location-demo.local.toml --transport http call measure_area '{"vertices":[{"latitude":0,"longitude":0},{"latitude":0,"longitude":1},{"latitude":1,"longitude":0}]}'
{"area":6154854786.72143,"perimeter":378793.4476424126}
```

**Save and find places.**

- Prompt: "Save the Eiffel Tower as a place tagged landmark, then list the places within 5 km of the Louvre."
- Requests: `create_place` with the name, coordinates and tag, then `find_nearby_places` with the Louvre's point and a radius of 5000.
- Seen: the saved place with its id, then the places in the radius nearest first, each with its distance. Each result links to its places as `location://places/{id}` resources. A second `create_place` with the same name regardless of case fails with ``A place named `eiffel tower` already exists.``, the name as the call gave it.

**Change a place.**

- Prompt: "Add the tag paris to the Eiffel Tower place and move it to height 330."
- Requests: `list_places` or the id from earlier in the conversation, then `update_place` with `tags` (which replaces all tags, so the model sends the old ones too) and `height`.
- Seen: the updated place. `update_place` is annotated destructive, so a host that asks before destructive tools asks here.

**Page through places.**

- Prompt: "List all my saved places, 5 at a time."
- Requests: `list_places` with `limit` 5, then again with the returned `nextCursor` as `cursor` while one is present.
- Seen: pages of places in creation order.

## Resources

**Read a place as a resource.**

- Prompt in Claude Code: type `@` and pick a place from the list; or ask "Read the resource location://places/<id> and tell me its tags."
- Requests: `resources/list` for the mentions, `resources/read` of `location://places/{id}`.
- Seen: the places offered as `@` mentions, and the place's JSON when the model reads it. `resources/list` shows each place under its name, with its description or its coordinates in words. Claude Code documents no support for resource templates, so jobs are not offered as mentions.

In the demo host, the listings and the read:

```text
location-demo> resources
location-demo> templates
location-demo> read location://places/<id>
```

`templates` lists `location://places/{id}`, `location://jobs/{id}` and `location://jobs/{id}/result`. A read of an id that is no place prints `error -32602: No place with id ...`, and `error -32002` on 2025-11-25.

## Change notifications

Not shown by Claude Code; use two demo hosts.

**Follow a place while it changes.**

- In the first host, `location-demo> subscribe location://places/<id>`.
- In a second host, `call update_place {"id":"<id>","description":"Changed."}`.
- Requests: on 2026-07-28 the first host opens a `subscriptions/listen` stream with the URI; on 2025-11-25 (`--protocol 2025-11-25`) it sends `resources/subscribe`. The service publishes `place.updated`, which the server turns into `notifications/resources/updated`.
- Seen in the first host, after its `Subscribed to location://places/<id>.`:

```text
changed: location://places/<id>
```

- Creating or deleting a place in the second host prints `changed: the resource list` in the first, in both eras. The host does not read the resource on a change; `read location://places/<id>` does.
- `unsubscribe location://places/<id>` stops following it. As one command, `subscribe location://places/<id>` prints the changes until Ctrl+C and exits with status 0:

```bash
deploy/location-demo --config deploy/location-demo.local.toml --transport http subscribe location://places/<id>
```

- When the server drops a stream that did not take a notification within 5 seconds, the 2026-07-28 host listens again, and changes in between are not replayed.

## Batch conversions

**A file, as a task (2026-07-28).**

- Prompt in Claude Code: "Convert samples/grid-1000.csv to ECEF."
- Requests: `convert_file` with `path` `samples/grid-1000.csv` and `to` `ecef`. Claude Code declares the Tasks extension, so the call answers at once with a task whose id is the job's; Claude Code then reads it with `tasks/get` until it ends.
- Seen: the footer shows one MCP task while the job runs, about 20 seconds at the shipped 20 ms per point, and `/tasks` lists it with its status message, "Converted N of M points". Stopping it there cancels the job. When it completes, the model receives the job and links to `location://jobs/{id}/result` and `location://jobs/{id}`; with 1000 points the result does not carry them, so the model reads the second link if it needs them.

**A file, as one call (2025-11-25).**

- Prompt: the same, in `MCP_PROTOCOL_NEGOTIATION=legacy claude`.
- Seen: one tool call that returns when the job ends. A request with a progress token receives `notifications/progress` meanwhile; Claude Code documents no display of them.

**Progress and cancellation in the demo host.** Start it with `--protocol 2025-11-25` and run `call convert_file {"path":"samples/capitals.csv","to":"ecef"}`: the call prints each progress notification as it arrives, as `progress 25/40: Converted 25 of 40 points`, with the session's log lines at `info`, and then the result, whose text ends in the links to `location://jobs/<id>/result` and `location://jobs/<id>`. [demo-host.md](demo-host.md#cancelling) shows such a session with `samples/grid-1000.csv`.

On 2026-07-28 the host declares the Tasks extension, so the same command prints the task instead: `task <id>: working, Queued`, then every status message that differs from the last, then the result as a call's, as [demo-host.md](demo-host.md#tasks) shows. Ctrl+C during the command cancels it. A task gets `tasks/cancel`; the host keeps following it and prints its final status, `task <id>: cancelled`, or `completed` if the job finished first, and a second Ctrl+C stops the following and leaves the task to the server. Any other request, a call on 2025-11-25 for one, is abandoned and the host prints `cancelled`; the server cancels the job in either case. In an interactive session Ctrl+C no longer ends the host; `quit` does. A one command cancelled with Ctrl+C ends the host with status 130.

**Points in the prompt.**

- Prompt: "Convert these three points from ECEF to latitude and longitude: ..." with coordinates.
- Requests: `convert_points` with `from` `ecef`, `to` `llh` and the points; the job is small, so the result carries the converted points as structured content.

**A GeoJSON file.**

- Prompt: "Convert samples/landmarks.geojson to ECEF."
- Requests: `convert_file`; the file's ten `Point` features and one `MultiPoint` give 12 points in `llh`.
- Seen: the job, and the 12 converted points in input order.

**A file that does not fit.**

- Prompt: "Convert /etc/passwd to ECEF." (or a path outside `samples/`)
- Seen: an `isError` result that names `path` and the allowed directories, and not where the path led.

## Prompts and completion

The MCP prompts take their arguments after the command, in two forms in Claude Code; the first is how its command menu lists them, the second the form without the menu's label:

```text
/location:convert-file (MCP) samples/capitals.csv ecef
/mcp__location__convert-file samples/capitals.csv ecef
```

`/location:convert-file samples/capitals.csv ecef`, without `(MCP)`, is an unknown command. For the stdio server the command is `/location-stdio:convert-file (MCP) ...`.

- **`convert-file`.** Requests: `prompts/get`, which returns one user message asking the model to convert the file with `convert_file` and summarize it. The model then calls `convert_file`. Seen: the point count, the extent and a few converted points. The prompt does not open the file; a path outside the allowed directories fails when the tool is called.
- **`explore-place`.** `/location:explore-place (MCP) <id> 5000`. Requests: `prompts/get`, which reads the place and embeds it as `location://places/<id>`, then `find_nearby_places` within 5000 m. Seen: the places nearby with their distances and bearings. The radius is optional, 10000 m when omitted.
- **`compare-places`.** `/location:compare-places (MCP) <id> <id>`. Requests: `prompts/get`, which embeds both places, then `measure_distance` three times, once per method. Seen: the three distances and an explanation of the differences.

Ask for `list_places` first to get ids. Prompt arguments are single tokens, so places are given by id. A missing argument, an unknown place, a `to` that is no frame or a radius that is no number above 0 is a `-32602` error that names the argument.

Claude Code documents no argument completion. The demo host asks the server for it:

```text
location-demo> prompts
compare-places <from> <to>
convert-file <path> <to>
explore-place <place> [<radius>]
location-demo> complete convert-file to e
ecef
enu
location-demo> complete convert-file path samples/
samples/capitals-ecef.csv
samples/capitals.csv
samples/grid-1000.csv
samples/landmarks.geojson
location-demo> complete explore-place place eif
location-demo> complete location://places/{id} id eif
```

The last two complete a place by id or by name regardless of case, the second with the resource template of a place. `complete explore-place radius` gives 1000, 5000, 10000 and 50000. `prompt explore-place place=<id>` prints the messages the prompt returns, the place embedded as `resource: location://places/<id>` with its JSON, then the request to the model.

## Questions to the user

**The ENU origin.**

- Prompt: "Convert latitude 48.8606, longitude 2.3376 to ENU." (no origin named)
- Era: both. On 2026-07-28 the call answers `input_required` with an `elicitation/create` request under the key `origin` and a sealed `requestState`; Claude Code asks, then retries the call with the answer. On 2025-11-25 the server sends `elicitation/create` during the call.
- Seen: a dialog in the terminal with the form's fields: latitude, longitude and height. After an answer the call converts; on decline or cancel the call ends with an error naming `origin`. In the demo host, the answers can come from a pipe:

```text
$ printf '\n91\n48.8584\n2.2945\n\n' | deploy/location-demo --config deploy/location-demo.local.toml --transport stdio call convert_coordinates '{"from":"llh","to":"enu","point":{"latitude":48.8606,"longitude":2.3376}}'
ENU coordinates are east, north and up offsets from an origin, and the call gives none. Enter the origin on the WGS 84 datum.
Accept, decline or cancel? [accept]
Latitude: Geodetic latitude in degrees, from -90 to 90. [number, from -90 to 90, required]
91 exceeds the maximum, 90.
Longitude: Longitude in degrees, from -180 to 180. [number, from -180 to 180, required]
Height: Meters above the WGS 84 ellipsoid. [number, default 0]
{"point":{"east":3162.4957362757727,"north":245.55120831398912,"up":-0.7872777850267312}}
```

- A batch asks too: "Convert samples/capitals.csv to ENU" asks before the job is created, since the file names no origin.
- A host that declares no elicitation is not asked: the call fails with the origin error, and the model can ask the user in words.

**Confirm a deletion.**

- Prompt: "Delete the place Eiffel Tower."
- Requests: `list_places` for the id, then `delete_place`, which reads the place and asks for `confirm` with a message naming the place and its coordinates.
- Seen: a dialog in the terminal with the one field `confirm`. Yes deletes the place and answers `deleted` true with the place as it was; no, decline or cancel deletes nothing and answers `deleted` false, which is no error. An unknown id is an error naming it, without a question. A host without elicitation gets the deletion without a question.

## Deprecated features

Logging, sampling and roots are offered to clients of 2025-11-25 only; on 2026-07-28 none of them exists.

**Logging.**

- Demo host: `--protocol 2025-11-25`, then `level debug` and `call create_place {"name":"Demo place","latitude":51.5007,"longitude":-0.1246}`.
- Requests: `logging/setLevel`, then the tool call. The server's session sends `notifications/message` from the logger `location-mcp`.
- Seen, as the messages arrive:

```text
log debug location-mcp: "Tool call `create_place` with 60 bytes of arguments."
changed: the resource list
log info location-mcp: "A place was created."
```

- At `debug`, each tool call is logged with the size of its arguments, as in the first line; `changed:` is the host printing the list change the creation caused. No message carries arguments or results. On 2026-07-28, `level` prints that logging is offered on 2025-11-25 only and sends nothing.

**Sampling.**

- Demo host on 2025-11-25: `call describe_place {"id":"<id>"}`. The tool is listed only to a client that declared sampling, so on 2026-07-28 the call is an unknown tool.
- Requests: the server reads the place and sends `sampling/createMessage` with a system prompt, the place as JSON and a limit of 200 tokens. The host has no model: the user types the reply.

```text
location-demo> call describe_place {"id":"<id>"}
The server asks for a model's reply of at most 200 tokens.
system: You write gazetteer entries. The user gives a saved place as JSON. Answer with one factual sentence about the place, as a gazetteer would describe it, and nothing else.
user: {"id":"<id>","name":"Demo host sampling http","latitude":51.5007,"longitude":-0.1246,...}
Type the reply; an empty line declines.
> A clock tower at the north end of the Palace of Westminster in London.
```

- Seen: the updated place with that sentence as its description. An empty reply ends in `Error: The client refused or failed to ask its model; the place keeps its description.`

**Roots.**

- Era: 2025-11-25, over stdio. Copy `samples/capitals.csv` to `artifacts/demo-roots-check.csv`, below the repository root, which the demo host declares as a root, but outside the server's `[files] roots`.
- Demo host: `call convert_file {"path":"artifacts/demo-roots-check.csv","to":"ecef"}` converts on 2025-11-25 and is refused on 2026-07-28 with `Error: path: outside the allowed directories: ...`.
- Claude Code with `MCP_PROTOCOL_NEGOTIATION=legacy` and the `location-stdio` server: "Convert artifacts/demo-roots-check.csv to ECEF." works for the same reason, since Claude Code answers `roots/list` with its launch directory and the directories added to the session. The `location` server, in its container, sees none of the host's directories.

## The map view

Claude Code does not render it. In MCPJam Inspector, connected over Streamable HTTP as [client-setup.md](client-setup.md#mcpjam-inspector-the-map-view) describes, run `list_places` in the Playground:

- Requests: `tools/call` `list_places`, then, because the tool's metadata names `ui://location-mcp/map`, `resources/read` of that URI by the host.
- Seen: a Leaflet map with a marker per place. Running `find_nearby_places` also draws the radius; `measure_distance` the geodesic between two points; `convert_points` with more than 100 points makes the view read the points from `location://jobs/{id}/result` through the host. A click on the map offers "Places near here".
- In Claude Code, the same tools answer with their ordinary text and structured results. The demo host shows that the server serves the view: `read ui://location-mcp/map` prints `text/html;profile=mcp-app` and its size.

## Errors

- Prompt: "How far is latitude 91, longitude 2.2945 from London?"
- Seen: the model's call is refused by the tool's schema or the service with a line that names the argument, which the model corrects; the demo host prints the same:

```text
$ deploy/location-demo --config deploy/location-demo.local.toml --transport http call measure_distance '{"from":{"latitude":91,"longitude":2.2945},"to":{"latitude":51.5007,"longitude":-0.1246}}'
Error: from.latitude: Too big: expected number to be <=90
```

- With the service stopped (`docker compose stop location-service`), any tool answers "The location service is unavailable. Try again shortly.", and the next call after `scripts/up.sh` succeeds. A resource read or listing in that state is a `-32603` protocol error with the same sentence.
