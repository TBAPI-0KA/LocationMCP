## Why

The second half of the demo host covers what goes on after a request. On 2026-07-28 a batch conversion becomes a task that the host follows to its end. A running command can be cancelled from the keyboard. The host follows resource changes in both eras and shows each notification as it arrives. These are the features Claude Code shows least, or not at all: a task's status, cancellation and resource subscriptions.

## What Changes

- On 2026-07-28 the host declares the Tasks extension. A call answered with a task is followed with `tasks/get` at the task's poll interval, each new status message is shown, and the result is shown when the task ends.
- Ctrl+C during a command cancels it and returns to the prompt. A task gets `tasks/cancel` and is followed to its final status. Any other request is abandoned, which sends `notifications/cancelled` or closes the HTTP response.
- `subscribe <uri>` and `unsubscribe <uri>`:
	- On 2026-07-28, one `subscriptions/listen` stream covers list changes and the subscribed URIs. It opens at connection, is replaced whenever the set changes, and opens again when the server ends it.
	- On 2025-11-25, the host sends `resources/subscribe` and `resources/unsubscribe`, and list changes arrive from the handshake on.
	- In both eras each notification is printed as it arrives, also while the user types.
- `docs/demo-host.md` covers tasks, cancellation and subscriptions.

## Impact

- `demo-host` gains requirements for tasks, cancellation and subscriptions, and its declared capabilities gain the Tasks extension.
- No new dependency: `futures` and `tokio-util`, already in the workspace, join the demo host's crate. The server and the service do not change.
