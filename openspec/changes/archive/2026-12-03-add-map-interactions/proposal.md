## Why

A map invites questions about what is on it, and MCP Apps lets a view ask its host for more than the result it was opened with. The view uses those requests where the map gives them a purpose: the saved places around a point the user picks, the user's selection in the model's context for the next prompt, more room to look, and the page the tile attribution points to.

## What Changes

- Nearby search: the user picks a point on the map and asks for the places around it. The view calls `find_nearby_places` through the host, with a radius that covers the visible map, draws the answer as the place drawings do, and leads back to the first drawing.
- Selection: a click on a drawn feature selects it, and the view tells the model about it with `ui/update-model-context` — a place by its name, id and coordinates, a point by its coordinates, a measurement by its values.
- Full screen: when the host offers the `fullscreen` display mode, a control asks for it with `ui/request-display-mode`, and another asks back for `inline`.
- Attribution: "OpenStreetMap" in the attribution links to its copyright page, opened with `ui/open-link`.
- The view offers each request only when the host announces it, and a refused request leaves the map as it was.
- The last commit of the stage: it also marks stage 4 done in `openspec/ROADMAP.md` and archives the umbrella `map-view`.

## Impact

- `mcp-map-view` gains the four interactions.
- `ViewHost` gains the requests; the server does not change.
- No new dependency.
