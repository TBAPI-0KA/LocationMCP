## Why

Sampling, roots and logging are deprecated by SEP-2577 in MCP 2026-07-28, but they are how clients of earlier revisions, 2025-11-25 included, share a model, their working directories and a log channel with a server. The prototype offers them to those clients only, documented as deprecated, so the modern path depends on none of them and the legacy path still shows what the protocol did before.

## What Changes

- Sampling, roots and logging are offered only to clients that negotiated a revision earlier than 2026-07-28. A 2026-07-28 client never receives a sampling or roots request or a log notification, and its `logLevel` in `_meta` is ignored.
- `logging` appears in the `initialize` result but not in `server/discover`.
- A new tool, `describe_place`, asks the client's model for a one-sentence description of a place and stores it as the place's description. It is listed only to legacy clients that declared `sampling`.
- `convert_file` also reads files inside the roots a legacy client declared with `roots`, next to the configured `[files] roots`. The server asks `roots/list` once per session and again after `notifications/roots/list_changed`.
- `logging/setLevel` sets a per-session level, `info` by default. Messages from the logger `location-mcp` report jobs, place changes, service outages and event feed connection changes to legacy sessions.
- `docs/development.md` documents the three features as deprecated, with the migration the specification recommends.
- New capability `mcp-legacy-features`; the allowlisted-directories requirement of `mcp-batch-conversions` is modified.

## Impact

- `location-mcp-server` gains a `legacy` module (sampling, roots, logging); `describe_place` joins the tool router; `convert_file` passes the client's roots to file access; the handler overrides `discover`.
- New dependency: the `url` crate for `file://` URIs. No new rmcp feature.
- The tool listing snapshot gains a case for a legacy client with sampling.
- This is the last commit of the stage: it also marks stage 3 done in `openspec/ROADMAP.md` and archives the umbrella `mcp-server`.
