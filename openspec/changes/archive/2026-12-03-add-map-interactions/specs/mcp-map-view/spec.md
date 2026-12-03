## ADDED Requirements

### Requirement: Nearby places from the map

When the host relays tool calls, the view SHALL let the user pick a point on the map and ask for the places near it. It SHALL then call `find_nearby_places` through the host with the point, a radius that reaches the farthest corner of the visible map but no more than 21,000,000 m, and a limit of 50, SHALL draw the answer as the place drawings do, and SHALL offer a way back to the drawing of the call that opened the view. Without relayed tool calls the view SHALL NOT offer the search.

#### Scenario: Search here

- **WHEN** the user picks a point and asks for the places near it
- **THEN** the view calls `find_nearby_places` through the host with the point's latitude and longitude, and draws the places it returns

#### Scenario: Back

- **WHEN** the user goes back after a search
- **THEN** the view shows the drawing of the call that opened it

#### Scenario: Failed search

- **WHEN** the search answers with `isError`
- **THEN** the view shows the result's text and keeps the drawing it showed

#### Scenario: Host without tool calls

- **WHEN** the host does not announce `serverTools`
- **THEN** the map offers no search

### Requirement: Selection in the model's context

When the user selects a drawn feature, the view SHALL tell the model with `ui/update-model-context`, in one text that names the feature: a place by its name, id and coordinates, a point by its coordinates, a measurement by its values. When the host refuses the update, the selection SHALL stay shown and nothing else SHALL change.

#### Scenario: Place selected

- **WHEN** the user selects the marker of a place named "Louvre"
- **THEN** the view sends `ui/update-model-context` with a text that holds "Louvre", the place's id and its coordinates

#### Scenario: Update refused

- **WHEN** the host answers the update with an error
- **THEN** the selection stays shown and the view shows no error

### Requirement: Full screen

When the host offers the `fullscreen` display mode, the view SHALL offer a control that requests it with `ui/request-display-mode`, and in full screen a control that requests `inline`. When the host does not offer it, the view SHALL offer neither.

#### Scenario: Enter full screen

- **WHEN** the host offers `fullscreen` and the user uses the control
- **THEN** the view requests the display mode `fullscreen`

#### Scenario: Back inline

- **WHEN** the view is in full screen and the user uses the control
- **THEN** the view requests the display mode `inline`

#### Scenario: Inline-only host

- **WHEN** the host offers only `inline`
- **THEN** the view shows no full-screen control

### Requirement: Attribution link

When the host announces `openLinks`, "OpenStreetMap" in the attribution SHALL link to `https://www.openstreetmap.org/copyright` and open it with `ui/open-link`; otherwise the attribution SHALL stay plain text.

#### Scenario: Link opened

- **WHEN** the user clicks "OpenStreetMap" in the attribution
- **THEN** the view sends `ui/open-link` with `https://www.openstreetmap.org/copyright`

#### Scenario: Host without links

- **WHEN** the host does not announce `openLinks`
- **THEN** the attribution is plain text
