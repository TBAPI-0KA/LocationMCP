## ADDED Requirements

### Requirement: MCP integration service instance

The MCP integration group of `scripts/test.sh` SHALL run against a location service instance on 127.0.0.1:43263 that uses the `location_test` database, SHALL start that instance and the test database when they are not running, SHALL wait until the instance reports ready or fail within a deadline, and SHALL stop the instance when the group ends, whatever its outcome.

#### Scenario: Group run

- **WHEN** a developer runs `scripts/test.sh --integration`
- **THEN** the Cargo integration tests find a ready service at 127.0.0.1:43263
- **AND** no service process remains afterwards

#### Scenario: Failing tests

- **WHEN** a Cargo integration test fails
- **THEN** the service instance is stopped, and the group fails

#### Scenario: Service does not start

- **WHEN** the instance does not report ready within the deadline
- **THEN** the group fails with the service's output, without running the Cargo tests
