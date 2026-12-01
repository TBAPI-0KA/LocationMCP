## Why

Places and batch jobs are data a host can read, mention and follow, not only call tools about. Resources give them stable `location://` URIs, completion helps a user type a place id, and subscriptions let a host see changes, made by any client of the service, without polling.

## What Changes

- Resources `location://places/{id}`, listed with cursor pagination, and the templates `location://places/{id}`, `location://jobs/{id}` and `location://jobs/{id}/result`; `resources/read` for all three.
- Completion of the place id argument of the place template.
- `resource_link` content items in the results of `create_place`, `update_place`, `list_places` and `find_nearby_places`.
- Subscriptions: `subscriptions/listen` for 2026-07-28 clients, `resources/subscribe` for earlier ones, both fed by the service's event stream through `EventFeed`.
- The capabilities `resources` (with `subscribe` and `listChanged`) and `completions`.
- Caching hints for the resource results of 2026-07-28.

## Impact

- New capability: `mcp-resources`. `mcp-tools` is unchanged; the resource links are a requirement of the new capability.
- `location-mcp-server` gains the resource handlers, the completion handler and the subscription hub; `location-mcp` starts the event feed at startup.
- `docs/development.md` describes the resources and how a host follows them.
- No new dependency.
