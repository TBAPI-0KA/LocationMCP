## Context

The batch tools answer with the job and, for at most 100 points, the converted points in input order; the points of every completed job are at `location://jobs/{id}/result` (`mcp-batch-conversions`, `mcp-resources`). A job carries `from`, `to` and `origin`, so a batch's origin is known even when the user gave it in answer to a question. A conversion within one frame returns its point unchanged.

## Decisions

### Positions

`geometry/positions.ts` turns a point of any frame into a latitude and a longitude: an LLH point as it is, an ECEF point through `ecefToLlh`, an ENU point through `enuToLlh` with its origin. A conversion is placed by its LLH side when it has one, else by its ECEF side, else by its ENU side with the origin. A point that the view knows only in ENU, without an origin, is left out and counted in a message.

- `convert_coordinates`: the input point from the arguments and the output from the result. The origin is the arguments' `origin`. When the user gave it in answer to a question the arguments lack it, but one side of the conversion is LLH or ECEF, unless both are ENU.
- `convert_points`: the points of the arguments and of the result, paired in input order, with the job's origin.
- `convert_file`: the points of the result, since the arguments hold a path, with the job's origin.
- The origin of an ENU conversion is drawn as a marker of its own.
- A popup gives the point's coordinates in the frames of the call, input and output where the call carries both; a batch point's popup is titled with its index, "Point 7 of 40". Converted points carry no labels: forty capitals at world scale would bury the map under them.

### Large batches

- A completed batch whose structured content has no `points` holds more than 100. When the host announces `serverResources` in the handshake, the view reads `location://jobs/{id}/result` through the host, parses the `application/json` text content and draws its points, paired with the arguments' points for `convert_points`. Otherwise it shows the job's count and that URI.
- `ViewHost` gains `readResource(uri)`, over the SDK's `readServerResource`, and `relaysResourceReads()`, true when the host announced `serverResources`. The scene builders stay pure: `scenes/index.ts` names the resource a result lacks, the controller reads it and builds the scene again with the points merged into the structured content. A read that fails, or holds no points, leaves the job's summary with the URI and the reason.
- Up to 10,000 points, the batch limit, are drawn as canvas circle markers whose popups are built when they open, not before.
- A failed or cancelled job reaches the view as an `isError` result or a cancellation, which `add-map-view` already shows. A batch result whose job did not complete names the job's status, not a resource it does not have.

### Tests

- `geometry/positions.ts` against `@location-mcp/geodesy`: an LLH point, the ECEF point at latitude 0 and longitude 0, an ENU point with its origin.
- Scenes: single conversions for each pair of frames, ENU to ENU without an origin, a batch of 40 points paired with its input, a file batch, a batch without points.
- The controller against mocks: a large batch read through `ViewHost` when the host relays resource reads, its URI shown when the host does not, and a failed read.
- Integration: the three tools carry the metadata in the listing; the updated snapshots.

## Risks

- [A host refuses to relay a large resource] → a full batch of 10,000 points is about 0.6 MB of JSON; a failed read leaves the job's summary and its URI, as for a host without resource reads.
