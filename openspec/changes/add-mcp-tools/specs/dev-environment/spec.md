## ADDED Requirements

### Requirement: Claude Code project configuration

The repository SHALL carry a `.mcp.json` that declares the server `location` over Streamable HTTP at `http://127.0.0.1:43261/mcp`, and the server `location-stdio` that launches the packaged binary in `deploy/` over stdio with `deploy/location-mcp.local.toml`, so that Claude Code started from the repository root offers both servers for approval.

#### Scenario: HTTP server

- **WHEN** the stack is up and Claude Code starts in the repository root
- **THEN** `/mcp` lists `location`, and after approval its nine tools are available

#### Scenario: stdio server

- **WHEN** `scripts/build.sh` has built `deploy/` and the stack's service is up
- **THEN** `/mcp` lists `location-stdio`, and after approval its tools answer

#### Scenario: Legacy era

- **WHEN** Claude Code starts with `MCP_PROTOCOL_NEGOTIATION=legacy`
- **THEN** both servers connect with protocol revision 2025-11-25 and the tools return the same results
