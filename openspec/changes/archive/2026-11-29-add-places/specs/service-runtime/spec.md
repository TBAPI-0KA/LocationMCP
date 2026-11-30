## ADDED Requirements

### Requirement: Schema migrations at startup

Before it starts listening, the service SHALL connect to the database and apply every pending migration, and SHALL exit with a non-zero status without listening when the database is unreachable or a migration fails.

#### Scenario: Empty database

- **WHEN** the service starts against a database without its tables
- **THEN** it creates them through the migrations and then listens

#### Scenario: Migrated database

- **WHEN** the service starts against a database that has every migration
- **THEN** it applies none and listens

#### Scenario: Database unreachable

- **WHEN** the service starts and the database does not answer
- **THEN** it exits with a non-zero status and never listens
