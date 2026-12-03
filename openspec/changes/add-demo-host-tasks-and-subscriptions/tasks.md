## 1. Tasks

- [ ] 1.1 `DemoClient` declares the Tasks extension on 2026-07-28; unit test of the capabilities
- [ ] 1.2 `Connection::get_task` and `cancel_task`; `Session` follows a task at its interval and prints its status and its end; unit tests on paused time

## 2. Cancelling

- [ ] 2.1 The cancellation token per command, triggered by Ctrl+C while a command runs; Ctrl+C at the prompt discards the line
- [ ] 2.2 A call abandoned, a task cancelled and followed to its end, a second Ctrl+C; unit tests against mocks

## 3. Subscriptions

- [ ] 3.1 `Connection::listen`, `subscribe` and `unsubscribe`; `Subscriptions` with the listen stream of 2026-07-28 and the requests of 2025-11-25; `subscribe` and `unsubscribe` commands
- [ ] 3.2 Notifications printed from the stream and from `DemoClient`'s hooks; unit tests of `Subscriptions` against a mocked `Connection`

## 4. Documentation

- [ ] 4.1 `docs/demo-host.md`: tasks, cancellation and subscriptions in each era

## 5. Verify

- [ ] 5.1 `scripts/test.sh` passes
- [ ] 5.2 By hand against the stack, over each transport in each era: `samples/grid-1000.csv` with and without Ctrl+C, and a subscription while a second demo host updates the place
