## MODIFIED Requirements

### Requirement: Change notifications from service events

The server SHALL derive notifications from the service's events: a created place is a list change; an updated place changes its URI; a deleted place changes its URI and the list; job progress, completion, failure and cancellation change `location://jobs/{id}`, and a completed job also changes `location://jobs/{id}/result`; after the event feed signals a reset, the list changes and every subscribed URI is reported as updated.

#### Scenario: Created

- **WHEN** a place is created in the service
- **THEN** subscribed clients receive a resource list change

#### Scenario: Deleted

- **WHEN** a place is deleted in the service
- **THEN** clients subscribed to its URI receive an update for it, and every subscribed client receives a list change

#### Scenario: Job completed

- **WHEN** a job completes in the service
- **THEN** clients subscribed to `location://jobs/{id}` and to `location://jobs/{id}/result` each receive an update

#### Scenario: Reset

- **WHEN** the event feed signals a reset
- **THEN** clients receive a list change and an update for each URI they subscribed to

#### Scenario: Update before the feed connects

- **WHEN** a client subscribes to a place's URI before the event feed first connects, and the place is updated meanwhile
- **THEN** the client receives an update for that URI once the feed connects
