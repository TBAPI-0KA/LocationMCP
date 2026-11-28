## 1. Workspace and toolchain

- [x] 1.1 Virtual workspace in `mcp/`: `[workspace.dependencies]`, `[workspace.lints]`, `rust-toolchain.toml`, `rustfmt.toml`, `.cargo/config.toml`
- [x] 1.2 Crates `location-mcp-server` (library) and `location-mcp` (binary)

## 2. Runtime

- [x] 2.1 Configuration types and loader with `--config`
- [x] 2.2 `VERSION` reader
- [x] 2.3 `LocationMcpServer` with explicit server info and instructions
- [x] 2.4 Logging to stderr with filter and format from configuration
- [x] 2.5 `serve --transport stdio`
- [x] 2.6 `serve --transport http`: Streamable HTTP at `/mcp` with host and origin allowlists and request limits, `GET /health`
- [x] 2.7 `healthcheck` subcommand
- [x] 2.8 Shutdown on Ctrl-C and SIGTERM through one cancellation token
- [x] 2.9 `config/location-mcp.local.toml`

## 3. Test runner

- [x] 3.1 Test module `scripts/lib/test-mcp.sh`: rustfmt and Clippy in the static group, library and binary tests in the unit group, `tests/` in the integration group

## 4. Tests

- [x] 4.1 Unit: configuration parsing and errors, `VERSION` parsing
- [x] 4.2 Integration: in-process client per era, HTTP allowlists and request limits, legacy session, stateless request, `/health`, `healthcheck`, shutdown, stdio stream hygiene
- [x] 4.3 `scripts/test.sh` passes on a clean checkout
