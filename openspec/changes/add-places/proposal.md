## Why

Saved places are the service's persistent data and what stage 3 exposes as `location://places/{id}` resources. They need storage, a schema that the service brings up itself, paging that MCP cursors can wrap, and a search by distance that stays exact across the antimeridian and near the poles.

## What Changes

- `POST /api/v1/places` (201 with `Location`), `GET`, `PATCH` and `DELETE /api/v1/places/{id}`, and `GET /api/v1/places` with an opaque cursor, `limit` and `nextCursor`.
- `GET /api/v1/places/nearby?latitude=&longitude=&radius=&limit=`: a bounding-box prefilter in SQL, then the exact geodesic distance, nearest first, each item with its distance.
- A place: UUIDv7 `id`, `name` unique regardless of case (409 on conflict), optional `description`, `latitude`, `longitude`, `height` (default 0), `tags`, `createdAt`, `updatedAt`.
- TypeORM `EntitySchema` and migration classes; the migrations run at startup before the service listens, replacing stage 1's lazy connection: the service exits non-zero when they fail.
- The geodesy package gains the search bounding box.

## Impact

- New capability: `places`. `service-runtime` gains migrations at startup; `geodesy` gains the bounding box.
- The service no longer starts without its database.
- No new dependency.
