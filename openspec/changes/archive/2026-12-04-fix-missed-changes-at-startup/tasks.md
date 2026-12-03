## 1. Follower

- [x] 1.1 `FollowerTask::follow` signals `Reset` after `Connected` on every connection without an event id; `connected_before` removed; the doc comments of `FeedSignal::Reset` and the check updated
- [x] 1.2 The feed's unit and integration tests expect `Reset` after the first `Connected`; a unit test of the first connection

## 2. End-to-end tests

- [x] 2.1 `changes` makes each change once on every target
- [x] 2.2 `Host::until_printed` gives the reason `batches` still repeats over stdio

## 3. Documentation

- [x] 3.1 `docs/architecture.md` and `docs/mcp-features.md`: the reset of a connection without an event id, the first one included

## 4. Verify

- [x] 4.1 `scripts/test.sh` passes
