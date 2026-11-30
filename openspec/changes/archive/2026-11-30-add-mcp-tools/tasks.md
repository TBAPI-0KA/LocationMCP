## 1. Foundations

- [x] 1.1 `[service]` in `mcp/crates/location-mcp/src/config.rs`, `config/location-mcp.local.toml` and `config/location-mcp.docker.toml`; unit tests for a valid section, a missing section, an unknown key and a non-HTTP URL
- [x] 1.2 `LocationMcpServer::new(version, service)` holding `Arc<dyn LocationService>`; `main.rs` builds `HttpLocationService` from the configuration; update the stage 1 tests that construct the handler (`location-mcp-server/tests/integration/server.rs`, `location-mcp/tests/integration/support.rs`)
- [x] 1.3 The error mapping from `ServiceError` to result text in `location-mcp-server/src/tools/errors.rs`; unit tests for validation lines (pointer to path, array indexes, parameters), 404, 409, unavailable, timeout and an unexpected response

## 2. Tools

- [x] 2.1 `tools/geodesy.rs`: `convert_coordinates` with the `point` and `origin` checks, `measure_distance`, `find_destination` and `measure_area`; unit tests against `MockLocationService` for argument mapping, structured output and error texts
- [x] 2.2 `tools/places.rs`: `list_places`, `find_nearby_places`, `create_place`, `update_place` and `delete_place`; unit tests for argument mapping, the cursor pass-through, `description: null` and the 404 and 409 texts
- [x] 2.3 The router wiring in `lib.rs`: `list_tools` and `call_tool` by hand, annotations and titles per the umbrella, `-32602` for an unknown tool, and an `isError` result naming the member for arguments that do not deserialize (`serde_path_to_error`)
- [x] 2.4 Cache hints: `ttlMs` 300000 and `cacheScope` public on 2026-07-28 for `tools/list` and `server/discover`
- [x] 2.5 Rewrite `SERVER_INSTRUCTIONS` (conventions and when to use which tool, under 4,096 characters)

## 3. Integration tests

- [x] 3.1 In-process tests over the duplex transport in both eras with a mocked service: `tools/list`, each tool, the `isError` paths, the protocol errors, `resultType` on 2026-07-28 only, the instructions' length and equality
- [x] 3.2 An HTTP-level stateless `tools/call` on an ephemeral port
- [x] 3.3 insta snapshot of the tool listing

## 4. Claude Code

- [x] 4.1 `.mcp.json` with `location` and `location-stdio`; verify on Windows that `deploy/location-mcp` resolves to the `.exe`, and if it does not, move the stdio entry into a documented `claude mcp add` command
- [x] 4.2 `docs/development.md`: the section on using the server from Claude Code, covering the stack, approving the project servers, `/mcp`, trying the tools and `MCP_PROTOCOL_NEGOTIATION=legacy`
- [x] 4.3 Try the tools from Claude Code in both eras against the running stack

## 5. Verify

- [x] 5.1 `scripts/test.sh` passes, and `docs/development.md` describes the `[service]` section where it lists the configuration keys
