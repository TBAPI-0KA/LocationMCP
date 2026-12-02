## Context

The tools exist, the resources of `add-mcp-resources` give places a URI, and `add-batch-conversions` gave the server `FileAccess`. Prompts compose them. The umbrella (`mcp-server`) names the prompts and the registration style: a `PromptRouter` with `PromptRoute`, not attribute macros. Claude Code splits prompt arguments on whitespace, so every argument is a single token, and places are addressed by id, since a name may contain spaces.

## Decisions

### The prompts

All messages are the same in both eras and are built by the pure functions of `prompts::messages` over validated arguments; the handlers `convert_file`, `explore_place` and `compare_places` in `prompts` validate and read the places:

- `convert-file`: arguments `path` and `to` (`llh`, `ecef` or `enu`), both required. One user message asks the model to convert the file with `convert_file` into the frame, and to summarize the result: the point count, the extent, and a few converted points.
- `explore-place`: arguments `place` (a place id, required) and `radius` (meters, optional, default 10000). The messages embed the place as a resource (`location://places/{id}`) and ask the model to find nearby places with `find_nearby_places` and describe them with their distances and bearings; `measure_distance` gives the azimuths.
- `compare-places`: arguments `from` and `to` (place ids, required). Both places are embedded as resources, with a request to measure the distance with all three methods of `measure_distance` and to explain the differences.

An embedded resource is a message content of type `resource` holding the place's JSON, so the model has the coordinates without a tool call; the text of the message names the same URI.

### Validation

`prompts/get` reads each place through `LocationService` before building the messages, which is also what embeds it. An unknown place id, which the service answers with a 404 or a validation problem, is `-32602` naming the argument (`place`, `from` or `to`), through `resources::unknown_id_error`, the rule the resource reads and the tasks follow, as is a `to` of `convert-file` that is no frame, or a `radius` that is not a number in (0, 2.1e7], the service's search limit. A missing required argument is `-32602` too. An unreachable service is `-32603` with the fixed message of the umbrella. `convert-file` does not open the file: the path is checked by `convert_file` when the model calls it.

### Registration and caching

The prompts are registered with `PromptRoute::new_dyn` in a `PromptRouter` built by `prompts::router`, and `get_prompt` and `list_prompts` are implemented by hand to delegate to it, as the tools are. `prompts/list` carries `ttlMs` 300000 and scope `public` on 2026-07-28. `get_info` declares `prompts` without `listChanged`.

### Completion

The `complete` handler of the server sends a `ref/prompt` request to `prompts::completion`, which dispatches on the prompt name and the argument name; a `ref/resource` request still goes to `resources::completion`. The server holds the `FileAccess` of the batch tools for the path completion. `FileAccess` gains `working_dir()`, the canonical working directory, which `FsFileAccess::new` resolves once when it is built and so returns `io::Result`; the composition root stops startup with a message when it fails. The relative-or-absolute form is a pure function of the candidates and that directory. The values of a frame or radius keep the order listed; the files are sorted:

- `to` of `convert-file`: the frames, filtered by prefix.
- `radius` of `explore-place`: 1000, 5000, 10000 and 50000, filtered by prefix.
- `place` of `explore-place`, and `from` and `to` of `compare-places`: place ids, matched exactly as for the place resource template, by reusing its matcher and its 1,000-place scan.
- `path` of `convert-file`: files with the extension `.csv`, `.geojson` or `.json` under the `[files] roots` directories, searched at most 3 directory levels deep (a constant). `FileAccess` lists the candidates; each is given as the path `convert_file` accepts, relative to the server's working directory when the file lies under it and absolute otherwise. The server filters them by prefix, sorts them and keeps at most 100, with `hasMore` and `total` when more match.

Any other reference or argument gets an empty completion.

### Tests

- Unit, with the service and `FileAccess` mocked: argument validation (frame, radius, unknown place, missing argument), message building for each prompt, and completion per argument, including the path form, the extension filter, the depth limit and the 100 limit.
- Integration, once per era over the in-process transport: `prompts/list`, `prompts/get` for each prompt, the errors, and `completion/complete` for every argument.
- An insta snapshot of `prompts/list`.

## Risks

- [A place argument typed as a name instead of an id] → the error names the argument, and completion offers ids matched by name, so the user picks one.
- [A deep or large directory tree slows path completion] → the search is limited to 3 levels and 100 values, and only the allowlisted directories are searched.
