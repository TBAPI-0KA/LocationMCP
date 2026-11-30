## Why

Converting many points is where stage 3 shows MCP progress notifications, Tasks and cancellation, so batches must run as jobs that report progress, can be cancelled, and outlive the request that started them. Single conversions stay immediate; a configured per-point delay makes batches slow enough to watch.

## What Changes

- `POST /api/v1/conversions/batch`: frames, an optional origin and up to a configured maximum of points → 202 with the job and `Location: /api/v1/jobs/{id}`.
- `GET /api/v1/jobs/{id}`: status `queued`, `running`, `completed`, `failed` or `cancelled`, `total`, `processed`, timestamps, `error`.
- `GET /api/v1/jobs/{id}/result`: the converted points once completed, 409 problem details before.
- `DELETE /api/v1/jobs/{id}`: cancels a queued or running job; 409 for a finished one.
- An in-process runner with a concurrency limit, a per-point delay, progress persisted at an interval, cancellation through an `AbortSignal`, and recovery at startup: jobs left `running` by a crash become `failed` with error `interrupted`.
- Jobs in PostgreSQL, with input and result as `jsonb`; a `[jobs]` section in every service file.

## Impact

- New capability: `batch-jobs`.
- Configuration files without `[jobs]` no longer load.
- No new dependency.
