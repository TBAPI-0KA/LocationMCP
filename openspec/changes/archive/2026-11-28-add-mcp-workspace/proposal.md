## Why

The MCP server needs its runtime before any tool exists: a Cargo workspace with formatting and lints enforced from the start, configuration from a file, both transports with their security checks, and an identity that both protocol eras can discover, so stage 3 only adds the MCP surface.

## What Changes

- Cargo workspace in `mcp/` with `location-mcp-server` (library: the MCP handler, still without tools, resources or prompts) and `location-mcp` (binary: configuration, logging, transports, shutdown, health check).
- Configuration from the TOML file passed with `--config`; unknown and missing keys are rejected.
- `serve --transport stdio`: MCP over stdin and stdout, logs on stderr only.
- `serve --transport http`: Streamable HTTP at `/mcp` with Host and Origin allowlists and request limits, and `GET /health`.
- One server identity — name, title, version, instructions — through `server/discover` for 2026-07-28 clients and through the initialize handshake for earlier revisions.
- `healthcheck` subcommand; graceful shutdown on Ctrl-C and SIGTERM.
- `scripts/test.sh` covers the Cargo workspace: rustfmt, Clippy with warnings denied, unit and integration tests.

## Impact

- New capability: `mcp-runtime`. `dev-environment` gains the Rust static checks.
- Development needs Rust stable; `mcp/rust-toolchain.toml` pulls in rustfmt and Clippy.
