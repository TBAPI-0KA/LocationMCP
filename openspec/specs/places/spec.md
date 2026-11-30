# places Specification

## Purpose
Saved places: named WGS 84 positions with an optional description and tags, created, read, updated, deleted and listed over REST with cursor pagination, and found by distance from a point.

## Requirements

### Requirement: Place representation

The API SHALL represent a place with `id`, `name`, `description` (absent when not set), `latitude`, `longitude`, `height`, `tags`, `createdAt` and `updatedAt`, the timestamps in ISO 8601 UTC.

#### Scenario: Defaults

- **WHEN** a place is created without description, height or tags
- **THEN** it has no `description`, `height` 0, empty `tags`, and equal `createdAt` and `updatedAt` in ISO 8601 UTC

### Requirement: Create a place

`POST /api/v1/places` SHALL create a place from `name`, `latitude`, `longitude` and the optional `description`, `height` and `tags`, and answer 201 with the place and a `Location` header of `/api/v1/places/{id}`.

#### Scenario: Created

- **WHEN** a client creates a place
- **THEN** the response is 201, and a `GET` of its `Location` returns the same place

### Requirement: Place identifiers

The service SHALL give each place a UUIDv7 `id`, so that ids sort in the order the places were created.

#### Scenario: Creation order

- **WHEN** three places are created one after another
- **THEN** their ids sort in the order of creation

### Requirement: Place fields

The service SHALL accept a `name` of 1 to 100 characters once surrounding whitespace is trimmed, and store it trimmed; a `description` of at most 1000 characters; at most 20 `tags` of 1 to 50 characters each; and coordinates as the coordinate validation allows. It SHALL answer a violation with 400 validation problem details.

#### Scenario: Name trimmed

- **WHEN** a place is created with the name "  Eiffel Tower "
- **THEN** its name is "Eiffel Tower"

#### Scenario: Blank name

- **WHEN** a place is created with a name of spaces only
- **THEN** the response is 400 with an error at `#/name`

#### Scenario: Too many tags

- **WHEN** a place is created with 21 tags
- **THEN** the response is 400 with an error at `#/tags`

### Requirement: Unique names

Place names SHALL be unique regardless of letter case: creating a place with, or renaming one to, a name that another place holds SHALL be answered with 409 problem details of type `/api/v1/problems/place-name-taken`.

#### Scenario: Same name in another case

- **WHEN** a place named "Louvre" exists and a client creates "LOUVRE"
- **THEN** the response is 409 of type `/api/v1/problems/place-name-taken`

#### Scenario: Rename to a taken name

- **WHEN** a client renames a place to the name of another place
- **THEN** the response is 409 and the place is unchanged

#### Scenario: Own name in another case

- **WHEN** a client renames the place "louvre" to "Louvre"
- **THEN** the response is 200 with the new spelling

### Requirement: Read a place

`GET /api/v1/places/{id}` SHALL answer 200 with the place, 404 problem details when no place has that id, and 400 validation problem details naming `id` when it is not a UUID.

#### Scenario: Unknown id

- **WHEN** a client requests a well-formed id that no place has
- **THEN** the response is 404 problem details

#### Scenario: Malformed id

- **WHEN** a client requests `/api/v1/places/not-a-uuid`
- **THEN** the response is 400 with an error whose `parameter` is `id`

### Requirement: Update a place

`PATCH /api/v1/places/{id}` SHALL change the members given, at least one of `name`, `description`, `latitude`, `longitude`, `height` and `tags`, with `description` null removing the description; it SHALL advance `updatedAt`, keep `createdAt`, and answer 200 with the place, or 404 problem details for an unknown id.

#### Scenario: Partial update

- **WHEN** a client patches only `height`
- **THEN** only `height` and `updatedAt` change

#### Scenario: Description removed

- **WHEN** a client patches `description` to null
- **THEN** the place has no `description`

#### Scenario: Empty patch

- **WHEN** a client patches with an empty object
- **THEN** the response is 400 validation problem details

### Requirement: Delete a place

`DELETE /api/v1/places/{id}` SHALL delete the place and answer 204, or 404 problem details for an unknown id.

#### Scenario: Deleted

- **WHEN** a client deletes a place
- **THEN** the response is 204, and a later `GET` of it is 404

### Requirement: List places

`GET /api/v1/places` SHALL answer with `items`, the places in creation order, at most `limit` of them (1 to 100, default 50), and `nextCursor`, an opaque string present only when more places follow, which the `cursor` parameter takes to continue after the last item.

#### Scenario: Pages

- **WHEN** five places exist and a client lists them with `limit` 2, following `nextCursor`
- **THEN** it receives pages of 2, 2 and 1 places in creation order, and the last page has no `nextCursor`

#### Scenario: Deletion between pages

- **WHEN** the last place of a page is deleted before the next page is requested with its cursor
- **THEN** the next page starts with the place created after it

#### Scenario: Invalid cursor

- **WHEN** `cursor` cannot be decoded
- **THEN** the response is 400 with an error whose `parameter` is `cursor`

### Requirement: Nearby places

`GET /api/v1/places/nearby` SHALL answer with `items`, the places within `radius` meters (more than 0 and at most 2.1e7, just above the longest WGS 84 geodesic) of the point (`latitude`, `longitude`) by geodesic distance, heights ignored, nearest first and at most `limit` (1 to 100, default 50), each item holding the `place` and its `distance` in meters.

#### Scenario: Order and distances

- **WHEN** places lie 1 km, 3 km and 2 km from the point and the radius is 5 km
- **THEN** the items come at 1 km, 2 km and 3 km, each with its distance within 1 mm

#### Scenario: Radius boundary

- **WHEN** one place lies 10 m inside the radius and another 10 m outside it
- **THEN** only the first is returned

#### Scenario: Across the antimeridian

- **WHEN** the point is at longitude 179.99 and a place within the radius at longitude −179.99
- **THEN** the place is returned

#### Scenario: Across a pole

- **WHEN** the point is at latitude 89.99 and a place within the radius lies on the other side of the pole
- **THEN** the place is returned

#### Scenario: Invalid radius

- **WHEN** `radius` is 0
- **THEN** the response is 400 with an error whose `parameter` is `radius`
