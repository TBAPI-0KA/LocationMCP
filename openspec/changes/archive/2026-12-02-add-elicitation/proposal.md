## Why

Two calls cannot proceed without the user: a conversion to or from ENU that lacks its origin, and the deletion of a place, which cannot be undone. Until now the first fails with an error the model must interpret, and the second runs unasked. MCP elicitation lets the server ask the user directly, and the two protocol eras ask in different ways: 2026-07-28 through a multi-round-trip request (MRTR) that carries sealed state, earlier revisions through a request during the call.

## What Changes

- `convert_coordinates`, `convert_points` and `convert_file` ask for the ENU origin when `from` or `to` is `enu` and `origin` is absent. A batch asks before it creates the job, and before it reads the file when the call names `enu`; when only the file's columns reveal ENU, right after parsing it.
- `delete_place` asks for confirmation before deleting. A refusal is a normal result with `deleted: false`; the output schema gains `deleted`.
- 2026-07-28 clients that declare elicitation get an `input_required` result with a sealed `requestState`; earlier revisions get an `elicitation/create` request during the call. Clients without elicitation keep the earlier behavior: the origin error, and deletion without a question.
- `requestState` is sealed with rmcp's `RequestStateCodec` (HMAC-SHA256), bound to the tool and its arguments and valid for 10 minutes. The optional `[request_state]` section of the configuration supplies the key; without it the key is generated per process.
- New capability `mcp-elicitation`; the ENU-origin and deletion requirements of `mcp-tools` and `mcp-batch-conversions` are modified.

## Impact

- `location-mcp-server` gains an `elicitation` module and the tool handlers gain the question step; `location-mcp` gains the optional `[request_state]` section and builds the state codec.
- New dependencies: rmcp features `elicitation` and `request-state`, and the crates `sha2`, `base64` and `getrandom`.
- The tool listing snapshot changes with the `delete_place` output schema.
- `docs/development.md` describes the two questions and how Claude Code shows them.
