## 1. Host requests

- [ ] 1.1 `ViewHost`: `callTool`, `updateModelContext`, `requestDisplayMode`, `openLink` and what the host announced; `AppViewHost` over the SDK

## 2. Interactions

- [ ] 2.1 Nearby search: the popup at a clicked point, the radius from the visible map, the call, its drawing and "Back"; unit tests for the radius and the controller
- [ ] 2.2 Selection and `ui/update-model-context`; unit tests for the texts and a refused update
- [ ] 2.3 The full-screen control; unit tests for both directions and for a host without the mode
- [ ] 2.4 The attribution link through `ui/open-link`; unit tests with and without `openLinks`

## 3. Verify

- [ ] 3.1 `scripts/test.sh` passes
- [ ] 3.2 In MCPJam Inspector: each interaction that the host offers
- [ ] 3.3 `docs/development.md`: the interactions in the map view's section, with what the verification host offers
