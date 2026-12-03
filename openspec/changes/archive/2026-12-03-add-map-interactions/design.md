## Context

Hosts differ in what they relay. In the stable revision of MCP Apps a host announces `serverTools`, `serverResources`, `openLinks` and its display modes in the handshake; model context updates are announced only in the draft, as `updateModelContext`, so the view sends them and takes a refusal as no support. A host may ask the user before it relays a tool call.

## Decisions

### Requests

`ViewHost` gains `callTool(name, arguments)`, `updateModelContext(text)`, `requestDisplayMode(mode)` and `openLink(url)`, over the SDK's `callServerTool`, `updateModelContext`, `requestDisplayMode` and `openLink`, and exposes what the host announced in the handshake. The controller offers an interaction only when the host announces it: the nearby search with `serverTools`, full screen when the available display modes include `fullscreen`, the attribution link with `openLinks`. A refused request leaves the map as it was; a failed search shows its error text.

### Events from the map

The renderer reports what the user does — a click on the map, on a shape, on the search button, on Back, on the full-screen control, on a link — through `MapListener`, which the controller implements, as it implements `ViewListener` for the host. The controller decides what each click does and answers with the renderer's calls; after every drawing and every change of the host context it hands the renderer one `Controls` value: the display mode the control offers, whether Back shows, whether links open. The view declares the display modes it supports, `inline` and `fullscreen`, in its handshake.

### Nearby search

- A click on the map outside any feature opens a popup at that point with a "Places near here" button. The radius is the geodesic distance from the point to the farthest corner of the visible map, in whole meters, at most 21,000,000 m, the tool's limit; the limit is 50 places. The clicked longitude is brought into [-180, 180] before the call, since the tool rejects any other.
- The answer is drawn as the place drawing of `find_nearby_places`, the point and the radius included. A "Back" control returns to the drawing of the call that opened the view; a new search from the search's drawing replaces it.
- The search is a call of the existing read-only tool, so no write happens from the view, and nothing new is asked of the user beyond what the host itself asks.
- The search circle has neither popup nor selection, so a click inside it reaches the map and offers a new search; the search point's popup gives the radius. The renderer makes any shape without either non-interactive.

### Selection

A click on a marker, path or area selects it: it is highlighted and its popup opens. The view sends `ui/update-model-context` with one text block: "Selected on the map: the place Louvre (id …), latitude 48.860600, longitude 2.337600." for a place, the coordinates for a point, the values for a measurement. Each update replaces the previous one, as the specification's rule of the last write has it. Names are inserted as the text they are; the update carries nothing the call's result did not already give the model. The scene builders write each shape's text, as a field of the `Scene` model, so the texts are pure and tested with the scenes.

### Answers that arrive late

Every drawing the view begins — a result, a cancellation, a search, Back, teardown — outdates the answers still awaited for earlier ones. A search answered after a newer drawing began is dropped. A batch read answered late still becomes the opening drawing, and shows only while the map shows the opening one. After teardown nothing is drawn.

### Full screen

A control in the map's corner, shown when the host offers `fullscreen`, requests that mode; in full screen the same control requests `inline`. The display mode that the host reports in its context change decides the map's size, as in `add-map-view`, not the answer to the request.

### Attribution link

"OpenStreetMap" in the attribution links to `https://www.openstreetmap.org/copyright`. A click is turned into `ui/open-link`, since the sandbox may forbid navigation and new windows. Without `openLinks` the attribution stays plain text. Leaflet's attribution control takes HTML strings only, so the view has its own: with `openLinks`, "OpenStreetMap" is a button styled as a link whose click reports the URL to the controller, so the document holds no external `href`, which its build would refuse.

### Tests

- The radius: from a point to the farthest corner of given bounds, against `geodesicInverse`, and capped at 21,000,000 m.
- The controller against mocks:
	- each interaction offered or not, by what the host announces;
	- the search calls `find_nearby_places` with the point, the radius and the limit, and draws the answer; an `isError` answer shows its text; "Back" restores the first drawing;
	- the selection's text for a place, a point and a measurement, and a refused update;
	- full screen requested and back;
	- the link opened through the host.
- The server does not change; its tests stay as they are.

## Risks

- [A host asks the user to approve every relayed tool call] → each call follows the user's own click, and a refusal leaves the map as it was.
