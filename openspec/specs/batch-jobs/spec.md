# batch-jobs Specification

## Purpose
Batch conversion of many points as asynchronous jobs: submitted over REST, processed in the background with stored progress, cancellable, and kept in the database together with their results.

## Requirements

### Requirement: Submit a batch

`POST /api/v1/conversions/batch` SHALL accept `from`, `to`, an `origin` under the same rules as a single conversion, and 1 to the configured `max_points` `points` in the `from` frame, and answer 202 with the job in status `queued` and a `Location` header of `/api/v1/jobs/{id}`.

#### Scenario: Accepted

- **WHEN** a client submits 100 valid points
- **THEN** the response is 202 with status `queued`, `total` 100, `processed` 0 and the job's `Location`

#### Scenario: Too many points

- **WHEN** a client submits one point more than `max_points`
- **THEN** the response is 400 with an error at `#/points`

#### Scenario: Invalid point

- **WHEN** the fourth point has latitude 91
- **THEN** the response is 400 with an error at `#/points/3/latitude`

### Requirement: Job status

`GET /api/v1/jobs/{id}` SHALL answer with the job: `id`, `status` (`queued`, `running`, `completed`, `failed` or `cancelled`), `from`, `to`, `origin` when given, `total`, `processed`, `createdAt`, `updatedAt`, and, once they apply, `startedAt`, `finishedAt` and `error`; or 404 problem details for an unknown id.

#### Scenario: Lifecycle

- **WHEN** a client polls a submitted job until it finishes
- **THEN** it sees `queued` or `running` with `processed` never decreasing, then `completed` with `processed` equal to `total` and both `startedAt` and `finishedAt` set

### Requirement: Job result

`GET /api/v1/jobs/{id}/result` SHALL answer 200 with the converted `points`, in input order, once the job is `completed`, and otherwise 409 problem details of type `/api/v1/problems/job-not-completed` carrying the job's status as `jobStatus`.

#### Scenario: Completed

- **WHEN** a job has completed
- **THEN** each result point equals the single conversion of the input point at the same position

#### Scenario: Not completed

- **WHEN** a client requests the result of a running job
- **THEN** the response is 409 of type `/api/v1/problems/job-not-completed` with `jobStatus` `running`

### Requirement: Cancel a job

`DELETE /api/v1/jobs/{id}` SHALL cancel a `queued` or `running` job, stop its processing and answer 200 with the job in status `cancelled`. Cancelling a job that is already `cancelled` SHALL answer 200 with the job unchanged, so a repeated cancel is harmless; for a job already `completed` or `failed` it SHALL answer 409 problem details of type `/api/v1/problems/job-finished` with `jobStatus`.

#### Scenario: Running job

- **WHEN** a client cancels a running job
- **THEN** the response is 200 with status `cancelled` and `finishedAt` set, and `processed` changes no more

#### Scenario: Queued job

- **WHEN** a client cancels a job that is still queued
- **THEN** the job never starts and has no `startedAt`

#### Scenario: Finished job

- **WHEN** a client cancels a completed job
- **THEN** the response is 409 of type `/api/v1/problems/job-finished` with `jobStatus` `completed`

#### Scenario: Repeated cancel

- **WHEN** a client cancels a job that is already cancelled
- **THEN** the response is 200 with the job, its `finishedAt` unchanged

### Requirement: Concurrency limit

The service SHALL run at most the configured `concurrency` jobs at once; further jobs SHALL stay `queued` and start in submission order as running jobs finish.

#### Scenario: One at a time

- **WHEN** `concurrency` is 1 and two jobs are submitted
- **THEN** the second stays `queued` until the first finishes, and then runs

### Requirement: Per-point delay

The service SHALL wait the configured `point_delay_ms` before converting each point of a batch, and SHALL NOT delay single conversions.

#### Scenario: Batch duration

- **WHEN** `point_delay_ms` is 50 and a job has 10 points
- **THEN** at least 500 ms pass between its `startedAt` and its `finishedAt`

#### Scenario: Single conversion

- **WHEN** `point_delay_ms` is 10000
- **THEN** `POST /api/v1/conversions` still answers within 1 s

### Requirement: Progress persistence

While a job runs, the service SHALL store its `processed` count at least once per configured `progress_interval_ms`, and SHALL store it equal to `total` on completion.

#### Scenario: Visible progress

- **WHEN** a job of 50 points runs with `point_delay_ms` 20 and `progress_interval_ms` 100
- **THEN** polling the job shows a `processed` strictly between 0 and 50 while it runs

### Requirement: Job persistence

The service SHALL store jobs with their input and result in the database, so that both remain available after a restart.

#### Scenario: Restart

- **WHEN** the service restarts after a job completed
- **THEN** the job and its result are answered as before

### Requirement: Interrupted jobs

At startup the service SHALL mark every job left `running` as `failed`, with error `interrupted` and `finishedAt` set, and SHALL process the jobs left `queued` in submission order.

#### Scenario: Running job

- **WHEN** the service starts while a job is stored as `running`
- **THEN** that job becomes `failed` with error `interrupted`

#### Scenario: Queued job

- **WHEN** the service starts while a job is stored as `queued`
- **THEN** that job runs and completes

### Requirement: Failed jobs

A job that fails for any other reason SHALL become `failed` with an `error` that reveals no internals, and the service SHALL log the cause.

#### Scenario: Unexpected failure

- **WHEN** converting a point throws an unexpected error
- **THEN** the job is `failed` with a generic `error` that omits the thrown message, and the log records that message

### Requirement: Jobs on shutdown

On shutdown the service SHALL stop its running jobs before it closes the database, and still exit with status 0 within the grace period; the jobs stopped this way SHALL count as interrupted at the next startup.

#### Scenario: Shutdown during a job

- **WHEN** shutdown is requested while a job runs
- **THEN** the process exits with status 0 within the grace period, and after a restart the job is `failed` with error `interrupted`
