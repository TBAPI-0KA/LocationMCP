## ADDED Requirements

### Requirement: Rust static checks

For the Cargo workspace, the static group of `scripts/test.sh` SHALL check formatting with rustfmt and lint every target with Clippy, warnings denied, and SHALL fail on any finding.

#### Scenario: Clippy warning

- **WHEN** a crate triggers a Clippy warning
- **THEN** the static group fails and names the file and line
