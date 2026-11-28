# dev-environment Specification

## Purpose
The developer environment: how tests run, which infrastructure they use, and what every script guarantees on Linux, macOS and Windows with Git Bash.

## Requirements

### Requirement: Single test entry point

`scripts/test.sh` SHALL run the static checks, unit tests and integration tests of every workspace, SHALL exit with a non-zero status when any of them fails, and SHALL accept `--static`, `--unit` and `--integration` to run only the selected groups.

#### Scenario: Full run

- **WHEN** a developer runs `scripts/test.sh` without flags
- **THEN** every group runs for every workspace, and the exit status is 0 only if all of them pass

#### Scenario: Selected group

- **WHEN** a developer runs `scripts/test.sh --unit`
- **THEN** only the unit tests run

### Requirement: TypeScript static checks

For the Bun workspace, the static group SHALL check formatting with Biome, lint with ESLint and type-check with `tsc`, and SHALL fail on any finding.

#### Scenario: Unannotated declaration

- **WHEN** a source file declares a variable or a parameter without a type annotation
- **THEN** the static group fails and names the file and line

### Requirement: Test database

Integration tests SHALL run against PostgreSQL from the project's `compose.yaml`, in a dedicated `location_test` database. `scripts/test.sh` SHALL start that database when it is not running and stop it again afterwards, and SHALL leave a database it found running untouched.

#### Scenario: Database down

- **WHEN** integration tests are selected and the Compose database is not running
- **THEN** the script starts it, waits until it is healthy, runs the tests and stops it

#### Scenario: Database up

- **WHEN** integration tests are selected and the Compose database is already running
- **THEN** the script runs the tests against it and leaves it running

### Requirement: Portable scripts

Every script in `scripts/` SHALL run unchanged under Bash on Linux and macOS and under Git Bash on Windows, and SHALL fail fast with a message naming the missing prerequisite when a required tool is absent or the Docker daemon is not running.

#### Scenario: Docker not running

- **WHEN** a script needs Docker and the daemon is not running
- **THEN** it exits with a non-zero status and says that Docker is not running

### Requirement: Rust static checks

For the Cargo workspace, the static group of `scripts/test.sh` SHALL check formatting with rustfmt and lint every target with Clippy, warnings denied, and SHALL fail on any finding.

#### Scenario: Clippy warning

- **WHEN** a crate triggers a Clippy warning
- **THEN** the static group fails and names the file and line
