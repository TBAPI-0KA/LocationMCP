## 1. Resource model

- [ ] 1.1 `ResourceUri` parser and builder in `location-mcp-server` (the `resources` module): the three templates, malformed URIs; unit tests
- [ ] 1.2 Place and job resource builders: listing entries with `name`, `title`, `description`, `mimeType` and `annotations.lastModified`, and the JSON contents of a place, a job and a result; unit tests against DTOs
- [ ] 1.3 The `resource_link` helper, and its use in `create_place`, `update_place`, `list_places` and `find_nearby_places`; unit tests of the helper and of each tool's content

## 2. Handlers

- [ ] 2.1 `list_resources` (pagination over the service cursor, page size 50), `list_resource_templates` and `read_resource` with the error mapping of the umbrella, and the caching hints; unit tests against a mocked `LocationService`
- [ ] 2.2 The completion matcher as a pure function, and `complete` for `ref/resource` `location://places/{id}` with the 1,000-place scan; unit tests
- [ ] 2.3 Capabilities in `get_info`: `resources` with `subscribe` and `listChanged`, and `completions`

## 3. Subscriptions

- [ ] 3.1 `SubscriptionHub` trait and its in-memory implementation: 2026-07-28 listeners, legacy sessions, delivery rules, dropping failed listeners; unit tests with fake sinks and peers
- [ ] 3.2 `accepted_subscription_filter`, `listen`, and the legacy `subscribe`, `unsubscribe` and session registration in `LocationMcpServer`
- [ ] 3.3 `EventRelay`: the event-to-notification mapping and the reset; unit tests against a mocked hub
- [ ] 3.4 Composition root in `location-mcp`: start the `EventFeed` once, wire the relay and the shared hub into every handler clone

## 4. Integration tests

- [ ] 4.1 `tests/integration/resources.rs`, both eras over the in-process transport with a mocked service: list and pagination, invalid cursor, templates, reads, not found, result before completion, unreachable service, completion, resource links in tool results
- [ ] 4.2 `tests/integration/subscriptions.rs`: `listen` acknowledgement and filtering, `updated` after a mocked event, `list_changed`, reset, cancellation; legacy `resources/subscribe`
- [ ] 4.3 An HTTP-level `subscriptions/listen` test: the acknowledgement, then a tagged notification
- [ ] 4.4 insta snapshot of `resources/templates/list`

## 5. Verification

- [ ] 5.1 `scripts/test.sh` passes
- [ ] 5.2 `docs/development.md`: the resources and templates, completion, resource links, and how a host follows changes in each era
