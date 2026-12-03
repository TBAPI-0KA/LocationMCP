## ADDED Requirements

### Requirement: Map view build

Bun SHALL build the map view from `service/apps/map-view` into one HTML document, `artifacts/map-view/map.html`, which the MCP server embeds when it is compiled. `scripts/build.sh`, the Cargo steps of `scripts/test.sh` and the MCP image SHALL build the view before they compile the server, and the two scripts SHALL fail, naming Bun, where it is missing.

#### Scenario: Fresh clone

- **WHEN** `scripts/build.sh` runs in a clone that has no `artifacts/`
- **THEN** it builds the view, then the server, and the binary in `deploy/` serves the view

#### Scenario: Changed view

- **WHEN** a source file of the view changes and `scripts/test.sh --integration` runs
- **THEN** the server under test serves the view built from the changed source

#### Scenario: Image

- **WHEN** `scripts/up.sh` builds the MCP image
- **THEN** the server in the image serves the view

#### Scenario: Bun missing

- **WHEN** `scripts/build.sh` runs where Bun is not installed
- **THEN** it fails before compiling, naming Bun
