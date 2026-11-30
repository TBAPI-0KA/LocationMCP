## 1. Legacy module and capabilities

- [ ] 1.1 Add the `url` crate to `mcp/Cargo.toml` and `location-mcp-server`
- [ ] 1.2 `legacy/` module in `location-mcp-server` with a scoped `#[allow(deprecated)]`, and the per-session state (level, roots) in the legacy session entries of `SubscriptionHub` (`add-mcp-resources`)
- [ ] 1.3 Declare `logging` in `get_info` and override `discover` to remove it; integration tests that `initialize` has it and `server/discover` does not

## 2. Logging

- [ ] 2.1 `legacy/logging.rs`: `SessionLog` with the level filter and the `set_level` handler, logger `location-mcp`; unit tests for the default level and the filter
- [ ] 2.2 Messages at the points in design.md: jobs, place changes, service outages, event feed transitions, tool-call sizes at debug; unit tests with a recording sink that no message carries arguments or results
- [ ] 2.3 Integration tests in the legacy era: `setLevel` filters, messages arrive for a job; on 2026-07-28, a `_meta` `logLevel` produces no notification

## 3. Sampling

- [ ] 3.1 `legacy/sampling.rs`: the `Sampler` trait over `Peer::create_message` (mockall under the `mocks` feature), the system prompt and the token limit constant; unit tests against mocks for text, refusal, empty text, non-text content and a service rejection
- [ ] 3.2 `describe_place` in the tool router with its annotations and output schema; `list_tools` adds it only for a legacy client that declared `sampling`
- [ ] 3.3 Integration tests: sampling answered stores the description, refused stores nothing, the tool is absent without the capability and on 2026-07-28; snapshot of the tool listing for a legacy client with sampling

## 4. Roots

- [ ] 4.1 `legacy/roots.rs`: the `ClientRoots` trait over `Peer::list_roots`, `file://` conversion and canonicalization, the per-session cache dropped by `on_roots_list_changed`; unit tests for URI forms, other schemes, missing paths and cache invalidation
- [ ] 4.2 `convert_file`: pass the client's canonical roots to `FileAccess` as additional allowed directories; the path completion of `add-mcp-prompts` is untouched
- [ ] 4.3 Integration tests: a temporary directory root widens `convert_file`, `roots/list_changed` makes the server ask again, a non-file root is ignored, a symbolic link out of a client root is refused, and a 2026-07-28 client's files outside the configured roots stay refused

## 5. Verification

- [ ] 5.1 `scripts/test.sh` passes
- [ ] 5.2 `docs/development.md`: a "Deprecated features" part naming SEP-2577, what each feature does here and the migration it recommends, the container note on client roots, and how to see them: an rmcp client, or a host on 2025-11-25 that supports them (Claude Code documents roots only)
