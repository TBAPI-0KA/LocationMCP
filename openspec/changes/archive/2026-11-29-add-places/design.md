## Context

The first persistence. Stage 1's data source connects lazily, so readiness can report a database that comes up late; the places need their schema before the first request, so startup now connects and migrates.

## Decisions

### Startup

`main.ts` initializes the data source and runs the pending migrations, each in its own transaction, before `startService`; a failure is logged and the process exits with status 1. The readiness probe keeps its query and timeout but no longer initializes the data source. In Compose the service already starts only once PostgreSQL is healthy.

### Migrations and entities

Migrations are classes implementing TypeORM's `MigrationInterface`, listed in the data source options next to the `EntitySchema` entities. The service ships as one bundle, so glob paths to migration files would find nothing. `synchronize` stays off; each change that alters the schema adds one migration.

`places`: `id uuid` primary key; `name text`; `description text` null; `latitude`, `longitude`, `height double precision`; `tags text[]`; `created_at`, `updated_at timestamptz`. A unique index on `lower(name)`, and an index on `(latitude, longitude)` for the bounding-box prefilter.

### Layers

`IPlaceRepository` (TypeORM with `EntitySchema`, query builder, bound parameters) → `IPlaceService` (ids, timestamps, name conflicts, nearby filtering) → `routes/places.ts`. All singletons in the container.

### Ids and timestamps

Ids come from `Bun.randomUUIDv7()` in the service: strictly increasing within the process, as a probe of 200,000 calls confirmed, and PostgreSQL compares `uuid` values bytewise, so `ORDER BY id` is creation order. The service sets the timestamps and serializes them with `toISOString()`.

### Name conflicts

The unique index decides: the repository maps a unique violation (SQLSTATE 23505) on it to a conflict, so two concurrent creations of one name cannot both succeed, and the check costs no extra query. A rename to the place's own name in another case touches only its own row and passes.

### Pagination

Keyset on `id`. The cursor is the base64url encoding of the last item's id; the next page is `WHERE id > :after ORDER BY id LIMIT :limit + 1`, and the extra row decides whether `nextCursor` is present. Insertions and deletions between pages neither repeat nor skip a place that existed throughout. A cursor that does not decode to a UUID is a validation error on `cursor`. The default limit 50 and maximum 100 are constants, shared with the nearby search.

### Nearby search

`boundingBox(center, radius)` joins the geodesy package as a pure function with property tests. Along any path, latitude changes by at most the distance over the smallest meridional radius of curvature, b²/a, and longitude by at most the distance over a·cos φmax, φmax being the largest absolute latitude in that band — so the box never excludes a place within the radius. The longitude range covers everything when the band reaches a pole or the half-width reaches 180°, and splits in two across the antimeridian. The repository selects the box with bound parameters; the service computes the geodesic distance of each candidate, keeps those within the radius, and sorts by distance, then id. Within the box, one statement loads only the places that can rank: the haversine distance d on the mean sphere bounds the geodesic within d·(1 ± 1%) and 1 µm, so a place whose lower bound exceeds the `limit`-th smallest upper bound, or the radius widened by 1%, cannot be among the nearest.

### Route order

`/api/v1/places/nearby` is registered before `/api/v1/places/{id}`, so the static segment wins over the parameter.

### Tests

- Unit: `IPlaceService` against a mocked repository — conflicts, patch rules, nearby filtering and order; routes with a mocked service; `boundingBox` properties.
- Integration against `location_test`, migrations applied once, tables truncated between tests: the repository and the endpoints end to end, pagination across deletions, the antimeridian and the pole; startup through the entry point against an emptied schema, a migrated one and an unreachable database.

## Risks

- [A large radius makes the box cover most of the table] → the exact filter keeps the results correct; PostGIS is a non-goal, and the prototype holds few places.
