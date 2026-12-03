# The demo host

`location-demo` is a terminal MCP host on the rmcp client. It connects to Location MCP over stdio or Streamable HTTP, in protocol revision 2026-07-28 or 2025-11-25, sends every kind of request the server answers, and asks the user what the server asks. It runs no model: the user picks tools, resources and prompts with commands, writes tool arguments as JSON, and answers forms and, on 2025-11-25, sampling requests.

Commands are run from the repository root in Bash; on Windows, use Git Bash.

## Starting it

`scripts/build.sh` builds the demo host with the server and copies both, with their configurations, into `deploy/`. Raise the stack first with `scripts/up.sh`: over HTTP the host talks to its MCP container, and over stdio the server it starts calls the stack's service on 127.0.0.1:43260.

```bash
scripts/build.sh
deploy/location-demo --config deploy/location-demo.local.toml --transport stdio
deploy/location-demo --config deploy/location-demo.local.toml --transport http --protocol 2025-11-25
```

- `--config <PATH>`: the configuration file; required.
- `--transport stdio|http`: required. `stdio` starts the configured server as `<binary> --config <config> serve --transport stdio` in the host's working directory, as Claude Code starts it, so `samples/capitals.csv` names the repository's samples. `http` sends the requests to the configured URL.
- `--protocol 2026-07-28|2025-11-25`: the revision; 2026-07-28 when omitted. 2026-07-28 connects with `server/discover` and carries the client's identity and capabilities in every request's `_meta`; 2025-11-25 connects with the `initialize` handshake and keeps a session.

The host announces itself as `location-demo`. The stdio server's standard error is kept rather than shown, since its logs would bury the session. When the connection fails, the host exits with status 1 and the reason, and over stdio with the server's last 20 lines; when the server exits during a session, the host prints those lines.

### One command

Words after the options are one command, run as the session runs a line: the JSON of `call` is one quoted argument. The host prints the command's output, without the banner, closes the connection and exits with status 0, 1 after a usage error, a protocol error or an `isError` result, or 130 when Ctrl+C cancelled the command:

```text
$ deploy/location-demo --config deploy/location-demo.local.toml --transport http call measure_area '{"vertices":[{"latitude":0,"longitude":0},{"latitude":0,"longitude":1},{"latitude":1,"longitude":0}]}'
{"area":6154854786.72143,"perimeter":378793.4476424126}
$ deploy/location-demo --config deploy/location-demo.local.toml --transport http call measure_distance '{"from":{"latitude":91,"longitude":2.2945},"to":{"latitude":51.5007,"longitude":-0.1246}}'
Error: from.latitude: Too big: expected number to be <=90
$ echo $?
1
```

`quit` is refused, having no session to end, and so is `unsubscribe`, having no subscription to stop; `subscribe` prints the changes until Ctrl+C, as in [Subscriptions](#subscriptions). A question during the command is asked on the terminal, and its answers can come from a pipe, as in [Questions](#questions).

### Interactive session

Without a command, the host prints a banner and reads one command per line at the prompt `location-demo> `, with line editing and history, until `quit` or the end of the input. Ctrl+C at the prompt discards the line being typed, and while a command runs it cancels the command, as in [Cancelling](#cancelling). A failed or cancelled command leaves the session open. Ending it closes the connection, which stops a stdio server. Progress, log messages and resource changes that arrive while a line is typed are printed above it.

```text
location-mcp a1b2c3d
revision 2026-07-28 over stdio
capabilities: completions, prompts, resources (subscribe, listChanged), tools
extensions: io.modelcontextprotocol/tasks, io.modelcontextprotocol/ui
location-demo>
```

The banner names the server and its version, the negotiated revision, the transport, the server's capabilities, and its extensions by identifier. Commands can come from a pipe or a file: the host runs them in order, shows no prompt, and exits with status 0 at the end of the input.

```bash
printf 'templates\nread ui://location-mcp/map\n' | deploy/location-demo --config deploy/location-demo.local.toml --transport stdio
```

## Configuration

`config/location-demo.local.toml`, which `scripts/build.sh` copies into `deploy/`:

```toml
[http]
url = "http://127.0.0.1:43261/mcp"

[stdio]
binary = "../deploy/location-mcp"
config = "../deploy/location-mcp.local.toml"

[roots]
directories = [".."]
```

- `[http] url`: the MCP endpoint for `--transport http`, the stack's container; an `http` URL.
- `[stdio] binary` and `[stdio] config`: the server and its configuration for `--transport stdio`, the packaged ones. A relative path resolves against the directory of the configuration file, so the file works from `config/` and from `deploy/`. A binary named without an extension takes the platform's executable suffix, `.exe` on Windows, as `.mcp.json` names the binary without one.
- `[roots] directories`: the roots declared to 2025-11-25 servers, each a `file://` root named after its directory; here the repository. Relative entries resolve like the paths above, and each is canonicalized at startup.

An unknown or missing key, a URL of another scheme, or a root that does not exist stops the host before it connects, naming the key or the directory.

## Commands

| Command                                               | Request                                                                                           |
| ----------------------------------------------------- | ------------------------------------------------------------------------------------------------- |
| `help`                                                | none: the commands                                                                                |
| `info`                                                | none: the banner and the server's instructions                                                    |
| `tools`                                               | `tools/list`, every page                                                                          |
| `call <tool> [<arguments>]`                           | `tools/call`; the arguments are a JSON object to the end of the line, `{}` when omitted          |
| `resources`                                           | `resources/list`, every page                                                                      |
| `templates`                                           | `resources/templates/list`                                                                        |
| `read <uri>`                                          | `resources/read`                                                                                  |
| `prompts`                                             | `prompts/list`                                                                                    |
| `prompt <name> [<argument>=<value> ...]`              | `prompts/get`                                                                                     |
| `complete <prompt or template> <argument> [<prefix>]` | `completion/complete`; a reference with `://` is a resource template, any other a prompt          |
| `level <level>`                                       | `logging/setLevel`, on 2025-11-25                                                                 |
| `subscribe <uri>`                                     | `subscriptions/listen` on 2026-07-28, `resources/subscribe` on 2025-11-25                         |
| `unsubscribe <uri>`                                   | `subscriptions/listen` on 2026-07-28, `resources/unsubscribe` on 2025-11-25                       |
| `quit`                                                | none: ends the session, as the end of the input does                                              |

An unknown command, a malformed line, or arguments that are not a JSON object print what is wrong and send nothing. A protocol error prints its code and message:

```text
location-demo> call measure_distance {"from":{"latitude":48.8584,"longitude":2.2945},"to":{"latitude":51.5007,"longitude":-0.1246}}
{"distance":340894.81613018847,"finalAzimuth":328.61314053899787,"initialAzimuth":330.4717508114143,"method":"geodesic"}
location-demo> call measure_distance {"from":
The arguments of `call` are not valid JSON: EOF while parsing a value at line 1 column 8.
location-demo> read location://places/00000000-0000-0000-0000-000000000000
error -32602: No place with id `00000000-0000-0000-0000-000000000000`.
location-demo> complete convert-file to e
ecef
enu
location-demo> complete convert-file path samples/
samples/capitals-ecef.csv
samples/capitals.csv
samples/grid-1000.csv
samples/landmarks.geojson
location-demo> read ui://location-mcp/map
text/html;profile=mcp-app, 621112 bytes
location-demo> prompts
compare-places <from> <to>
convert-file <path> <to>
explore-place <place> [<radius>]
```

What the host prints:

- Tool results: each content block in order. Text as it is, so the first block of a result with structured content is its JSON copy; a resource link as `link: <uri> (<name>)`; an embedded resource as `resource: <uri>` and its text. An `isError` result begins with `Error:`.
- Resource contents: text, pretty-printed when it is JSON; a blob, or an HTML document such as the map view, as its MIME type and size.
- Prompts: each message after its role; `prompt explore-place place=<id>` shows the place embedded as `resource: location://places/<id>` with its JSON, then the request to the model.
- Listings: one item per line. A tool with its title and the annotations that hold (`read-only`, `destructive`, `idempotent`, `open-world`); a resource with its name; a template as its URI template; a prompt with its arguments, required ones in angle brackets and optional ones in square brackets.
- Completions: the values, then the total and whether more exist when the server gives them.
- Progress, as each notification arrives: `progress 25/40: Converted 25 of 40 points`.
- Log messages, on 2025-11-25: `log info location-mcp: "A place was created."`, the data as compact JSON.
- Tasks, on 2026-07-28: `task <id>: working, Converted 25 of 1000 points`, the status and the status message, as in [Tasks](#tasks).
- Resource changes, as each arrives: `changed: location://places/<id>`, or `changed: the resource list`.

## Questions

A form shows the server's message and asks whether to accept, decline or cancel; an empty line accepts. On accept it asks the required fields first, in the order the schema lists them as required, then the others, each with its title, description, type, bounds, allowed values and default, and whether it is required. An empty line takes the default, leaves an optional field out, or asks a required field again. A value that does not parse, or lies outside the bounds or the allowed values, is asked again with the reason. Booleans take `y`, `yes`, `true`, `n`, `no` and `false`. The end of the input or Ctrl+C during a question cancels it. A URL-mode request, which the host does not declare, is declined.

The ENU origin, answered from a pipe with an empty line to accept, then 91, 48.8584 and 2.2945, and an empty line for the default height:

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

A declined origin ends the call with the tool's error:

```text
$ printf 'decline\n' | deploy/location-demo --config deploy/location-demo.local.toml --transport http --protocol 2025-11-25 call convert_coordinates '{"from":"llh","to":"enu","point":{"latitude":48.8606,"longitude":2.3376}}'
ENU coordinates are east, north and up offsets from an origin, and the call gives none. Enter the origin on the WGS 84 datum.
Accept, decline or cancel? [accept]
Error: origin: required when `from` or `to` is `enu`; the user was asked for it and gave none.
```

`delete_place` asks the same way, with one boolean, `confirm`.

On 2025-11-25 a sampling request shows the system prompt, each message with its role and the token limit, and the user types the reply. A non-empty reply goes back as the assistant's text, with the model name `location-demo` and the stop reason `endTurn`; an empty line declines with error code -1. With `describe_place`:

```text
location-demo> call describe_place {"id":"<id>"}
The server asks for a model's reply of at most 200 tokens.
system: You write gazetteer entries. The user gives a saved place as JSON. Answer with one factual sentence about the place, as a gazetteer would describe it, and nothing else.
user: {"id":"<id>","name":"Demo host sampling http","latitude":51.5007,"longitude":-0.1246,...}
Type the reply; an empty line declines.
> A clock tower at the north end of the Palace of Westminster in London.
```

The result is the place with that sentence as its description. An empty reply answers `Error: The client refused or failed to ask its model; the place keeps its description.`

## Tasks

On 2026-07-28 the host declares the Tasks extension, and the server answers `convert_points` and `convert_file` with a task. The host prints the task's id, status and status message, then reads the task with `tasks/get` at the task's `pollIntervalMs`, or every second when it suggests none, and prints a line whenever the status or the status message changes. A completed task prints its result as a call does, and an `isError` result fails the command; a failed task prints its error; a cancelled one says so.

```text
$ deploy/location-demo --config deploy/location-demo.local.toml --transport http call convert_file '{"path":"samples/grid-1000.csv","to":"ecef"}'
task <id>: working, Queued
task <id>: working, Converted 25 of 1000 points
task <id>: working, Converted 75 of 1000 points
...
task <id>: working, Converted 975 of 1000 points
task <id>: completed
Converted 1000 points from `llh` to `ecef`: job `<id>` completed. The points are at `location://jobs/<id>/result`.
link: location://jobs/<id>/result (job_result)
link: location://jobs/<id> (job)
```

On 2025-11-25 the same call prints the progress, as in [What each era shows](#what-each-era-shows).

## Cancelling

Ctrl+C while a command runs cancels it. A task gets `tasks/cancel` and is followed until its status is terminal: `cancelled`, or `completed` with the result when the job finished first. A second Ctrl+C stops the following and leaves the task to the server. Any other request is abandoned, and the host prints `cancelled`: over stdio and over 2025-11-25 HTTP, rmcp sends `notifications/cancelled`, and over 2026-07-28 HTTP it closes the response stream; either way the server cancels a batch job. The session then goes on, and a one command exits with status 130. A question has its own Ctrl+C, which cancels the question, and the call goes on with that answer.

The host starts a stdio server in a process group of its own, so Ctrl+C reaches the host only and the server keeps serving.

Ctrl+C after the second status message of a task:

```text
$ deploy/location-demo --config deploy/location-demo.local.toml --transport http call convert_file '{"path":"samples/grid-1000.csv","to":"ecef"}'
task <id>: working, Queued
task <id>: working, Converted 25 of 1000 points
task <id>: cancelled
$ echo $?
130
```

On 2025-11-25, after the third progress notification of a session at log level `info`, then `templates` and `prompts`; the server's message arrives after the call was abandoned:

```text
location-demo> level info
Log level set.
location-demo> call convert_file {"path":"samples/grid-1000.csv","to":"ecef"}
log info location-mcp: "Submitting a batch job of 1000 points."
progress 25/1000: Converted 25 of 1000 points
progress 50/1000: Converted 50 of 1000 points
progress 75/1000: Converted 75 of 1000 points
cancelled
location-demo> templates
location://places/{id}
location://jobs/{id}
location://jobs/{id}/result
location-demo> prompts
compare-places <from> <to>
convert-file <path> <to>
explore-place <place> [<radius>]
log info location-mcp: "The batch job of 1000 points was cancelled with its call after 1652 ms."
```

## Subscriptions

`subscribe <uri>` follows a resource and `unsubscribe <uri>` stops following it. Each change prints as it arrives, also while a line is typed: `changed: <uri>` for an update of a followed resource, and `changed: the resource list` when a place is created or deleted, without a subscription. The host does not read the resource; `read` does. A URI already followed, or one not followed, is said so and nothing is sent; a URI the server does not follow prints why and stays out.

- On 2026-07-28 the session keeps one `subscriptions/listen` stream with `resourcesListChanged` and the followed URIs, opened at the start of the session. `subscribe` and `unsubscribe` open a stream with the new set before they cancel the current one, so no change falls between the two, and a change both carry may print twice. When the server ends the stream, the host prints `The listen stream ended; listening again.` and opens one with the same set; changes in between are not replayed. When that fails, the host prints the error, and the next `subscribe` or `unsubscribe` opens a stream.
- On 2025-11-25 `subscribe` sends `resources/subscribe` and `unsubscribe` sends `resources/unsubscribe`. The server sends list changes to every session, from its handshake on, so they print in a one command too.

A session over HTTP on 2026-07-28, with the place's id as `<id>`:

```text
location-demo> subscribe location://places/<id>
Subscribed to location://places/<id>.
location-demo> subscribe location://places/<id>
Already subscribed to location://places/<id>; nothing was sent.
location-demo> call update_place {"id":"<id>","description":"Updated in a session on 2026-07-28."}
changed: location://places/<id>
{"createdAt":"2026-12-03T15:37:23.682Z","description":"Updated in a session on 2026-07-28.","height":0.0,"id":"<id>",...}
link: location://places/<id> (Demo host subscription check)
location-demo> unsubscribe location://places/<id>
Unsubscribed from location://places/<id>.
location-demo> unsubscribe location://places/<id>
Not subscribed to location://places/<id>; nothing was sent.
location-demo> call create_place {"name":"Demo host session check 2026-07-28","latitude":41.8902,"longitude":12.4922}
changed: the resource list
{"createdAt":"2026-12-03T15:44:04.833Z","height":0.0,"id":"<new id>",...}
link: location://places/<new id> (Demo host session check 2026-07-28)
```

As one command, `subscribe` opens the stream with the resource, or sends `resources/subscribe`, prints the changes until Ctrl+C, and exits with status 0. Here the place was updated by another host while it ran:

```text
$ deploy/location-demo --config deploy/location-demo.local.toml --transport stdio subscribe location://places/<id>
Subscribed to location://places/<id>.
changed: location://places/<id>
$ echo $?
0
```

## What each era shows

|                   | 2026-07-28                                                                                                                         | 2025-11-25                                                                                   |
| ----------------- | ---------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| Connection        | `server/discover`; stateless over HTTP                                                                                             | `initialize`; a session                                                                      |
| Declared          | form elicitation, the Tasks extension                                                                                              | form elicitation, sampling, roots without `listChanged`                                      |
| A question        | an `input_required` result: the host asks, then sends the call again with its `requestState` and the answers in `inputResponses`, for at most 10 rounds | `elicitation/create` during the call                                  |
| Tools             | 11                                                                                                                                 | 12: `describe_place` too, which the server lists to clients that declare sampling            |
| Log messages      | none; `level` prints that logging is offered on 2025-11-25 only, sends nothing and fails                                           | printed as they arrive; `level` sends `logging/setLevel`                                     |
| Roots             | none                                                                                                                               | `[roots] directories`; over stdio `convert_file` also reads the files below them             |
| Unknown resource  | `-32602`                                                                                                                           | `-32002`                                                                                     |
| Batches           | a task, followed with `tasks/get`                                                                                                  | the call with progress, then the result                                                      |
| Cancelling        | `tasks/cancel` for a task; any other request abandoned                                                                             | the request abandoned, with `notifications/cancelled`                                        |
| Changes           | one `subscriptions/listen` stream, from the start of a session                                                                     | `resources/subscribe`; list changes always                                                   |

The host declares neither URL elicitation nor the MCP Apps extension: a terminal cannot render the map, and the server answers the same without it.

The roots in practice: a copy of `samples/capitals.csv` in `artifacts/`, below the repository root but outside the server's `[files] roots`, converts over stdio on 2025-11-25 and is refused on 2026-07-28:

```text
$ deploy/location-demo --config deploy/location-demo.local.toml --transport stdio --protocol 2025-11-25 call convert_file '{"path":"artifacts/demo-roots-check.csv","to":"ecef"}'
log info location-mcp: "Submitting a batch job of 40 points."
log warning location-mcp: "The event stream of the location service is connected."
progress 25/40: Converted 25 of 40 points
log info location-mcp: "The batch job of 40 points completed after 843 ms."
Converted 40 points from `llh` to `ecef`: job `<id>` completed. ...
link: location://jobs/<id>/result (job_result)
link: location://jobs/<id> (job)
$ deploy/location-demo --config deploy/location-demo.local.toml --transport stdio call convert_file '{"path":"artifacts/demo-roots-check.csv","to":"ecef"}'
Error: path: outside the allowed directories: `<repository>/samples`.
```

The Compose container sees none of the host's directories, so roots widen only a server started over stdio.
