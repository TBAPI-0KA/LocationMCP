## Why

The service converts batches as background jobs with stored progress, and the MCP surface should make them usable: a client submits points or a coordinate file, follows the progress and gets the result. Claude Code lists 2026-07-28 Tasks under `/tasks`, so a long conversion belongs there; clients of earlier revisions get the same conversion as one call with progress notifications. Reading files on the host is the security-relevant part and needs an allowlist from the start.

## What Changes

- Tools `convert_points` (points in the call) and `convert_file` (a CSV or GeoJSON file from an allowlisted directory), both creating a service job.
- Execution as a Task for 2026-07-28 clients that declare `io.modelcontextprotocol/tasks`: the task id is the job id, and `tasks/get`, `tasks/update` and `tasks/cancel` map onto the job. The server declares the extension.
- Execution as one call for every other client, with `notifications/progress` when the request carries a progress token, and cancellation of the job when the client cancels the call.
- Results with structured content, `resource_link` items to the job's resources and a text summary.
- File access behind a `FileAccess` trait: allowlisted roots, canonicalization, size and point limits, CSV and GeoJSON parsing.
- Configuration sections `[files]` and `[tasks]` in both MCP configuration files.
- Samples in `samples/`: capitals as LLH and ECEF CSV, landmarks as GeoJSON, and a 1,000-point grid.
- Compose mounts `samples/` read-only into the MCP container; `.mcp.json` raises the HTTP server's timeout.

## Impact

- New capability `mcp-batch-conversions`; `dev-environment` gains the samples mount and the timeout.
- New crates in the server: `csv`, `geojson`, `dunce`.
- Other changes of the stage modify two requirements of this one: `add-elicitation` the ENU origin, `add-legacy-features` the file access.
- The tool listing snapshot grows by two tools, and the server's capabilities gain the Tasks extension.
