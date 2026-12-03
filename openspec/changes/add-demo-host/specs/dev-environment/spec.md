## MODIFIED Requirements

### Requirement: Deploy package

`scripts/build.sh` SHALL build the MCP server and the demo host natively in release mode into `artifacts/` and assemble `deploy/` from both binaries, their local configurations and `VERSION`, and SHALL fail if a source file, a debug symbol file (`.pdb`) or a source map would end up in `deploy/`.

#### Scenario: Clean package

- **WHEN** `scripts/build.sh` completes
- **THEN** `deploy/` holds the two binaries, their configurations and `VERSION`, and no `.pdb`, `.map`, `.rs` or `.ts` file

#### Scenario: Packaged demo host

- **WHEN** `deploy/location-demo --config deploy/location-demo.local.toml --transport stdio` runs from the repository root while the stack's service is up
- **THEN** it starts `deploy/location-mcp` and connects to it
