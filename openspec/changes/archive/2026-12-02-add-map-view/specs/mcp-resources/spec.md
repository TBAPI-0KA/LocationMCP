## MODIFIED Requirements

### Requirement: Resource cache hints

For 2026-07-28 clients the server SHALL mark `resources/list` results and the reads of places and jobs with `ttlMs` 0, and `resources/templates/list` results and the read of the map view `ui://location-mcp/map` with `ttlMs` 300000, all with scope `public`.

#### Scenario: Live data

- **WHEN** a 2026-07-28 client reads a place
- **THEN** the result carries `ttlMs` 0 and `cacheScope` `public`

#### Scenario: Templates

- **WHEN** a 2026-07-28 client calls `resources/templates/list`
- **THEN** the result carries `ttlMs` 300000 and `cacheScope` `public`

#### Scenario: Map view

- **WHEN** a 2026-07-28 client reads `ui://location-mcp/map`
- **THEN** the result carries `ttlMs` 300000 and `cacheScope` `public`
