## Context

Jobs are what stage 3 maps to MCP progress notifications and Tasks. The per-point delay is deliberate: without it, a few hundred points convert in microseconds and there is no progress to report.

## Decisions

### Storage

`jobs`: `id uuid` (UUIDv7, as for places); `status text` with a check constraint; `from_frame`, `to_frame text`; `origin jsonb` null; `points jsonb`, the input; `result jsonb` null; `total`, `processed integer`; `error text` null; `created_at`, `updated_at timestamptz`; `started_at`, `finished_at timestamptz` null; an index on `(status, id)` for the recovery queries. Its migration follows the places one. The result is written once, at completion. The job resource carries neither input nor result points, so a status read stays small whatever the batch size; it does carry the frames and the origin, so a job describes itself.

### Layers

`IJobRepository` (TypeORM) → `IJobService` (submit, read, result, cancel, problem mapping) and `IJobRunner` (queue, slots, recovery, stop) → `routes/jobs.ts`, with the batch route next to the single conversion. Points are converted by `IConversionService`, the single conversion's implementation.

### Runner

- In process: a FIFO of job ids in memory and `concurrency` slots. Submitting stores the job as `queued`, then enqueues it.
- At startup, after the migrations and before listening: one update turns `running` jobs into `failed` with error `interrupted`, and the `queued` ids, ordered by id, are enqueued again — their input is stored, so nothing is lost.
- A job: `running` and `startedAt`; for each point an abortable sleep of `point_delay_ms`, then the conversion; `processed` is written whenever `progress_interval_ms` has passed since the last write; after the last point one update writes the result, `processed = total`, `completed` and `finishedAt`.
- Every runner update is conditional on `status = 'running'`, and cancellation on `status IN ('queued', 'running')`, so the database settles a race between completing and cancelling: exactly one takes effect, and the other finds no row to update.
- Cancellation: the service's conditional update makes the job `cancelled`, then aborts the job's `AbortController`, which the runner holds per running job; the sleep ends at once and the runner drops the job without writing. A cancelled job still in the queue is skipped when dequeued.
- Failure: an unexpected error makes the job `failed` with the generic error "The job failed." and is logged with its cause.
- Shutdown: `stop()` refuses new work, aborts the running jobs and waits for them to settle; their rows stay `running` and become `interrupted` at the next startup, like after a crash. `RunningService` calls it after draining requests and before disposing the container, so no job writes after the data source closes.

### API details

- Cancelling answers 200 with the cancelled job rather than 202: the cancellation is settled by the time the response leaves.
- The two job conflicts carry `jobStatus`, so a client tells "not yet" (`queued`, `running`) from "never" (`failed`, `cancelled`) without another request.
- Cancel is idempotent: cancelling a job that is already `cancelled` answers 200 with the job as it is, so a client retrying a cancel — the MCP server forwarding a client's cancellation, say — never sees an error for an outcome it asked for. Only `completed` and `failed` jobs conflict.
- The result of a `failed` or `cancelled` job is the same 409 `job-not-completed` as for a running one: only completed jobs have a result.
- The batch schema takes `max_points` from configuration through the contracts factory.

### Configuration

`[jobs]` in every service file:

| Key | Local and docker | Meaning |
|---|---|---|
| `max_points` | 10000 | Points per batch; a full batch of LLH points stays under the 1 MiB body limit |
| `concurrency` | 2 | Jobs running at once |
| `point_delay_ms` | 20 | Delay before each point; a 500-point batch takes ten seconds. 0 is allowed |
| `progress_interval_ms` | 500 | Least frequent progress write while running |

The test file has the same keys with small values; tests that need slow or fast jobs set them in code.

### Tests

- Unit: the runner against mocked repository and conversion service — slots and order, progress cadence, cancellation during the sleep, a conditional update that loses, failure, recovery, stop; the service's problem mapping; the routes with mocks.
- Integration against `location_test`: the endpoints end to end with short delays; concurrency; recovery of `running` and `queued` rows at startup; shutdown during a job, then a restart.

## Risks

- [Jobs and results accumulate in the database] → nothing removes them; a prototype's volumes stay small.
- [A restart loses the progress of running jobs] → they are failed as `interrupted`, as specified, and resubmitting is cheap.
