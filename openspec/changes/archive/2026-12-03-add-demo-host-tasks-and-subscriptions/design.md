## Context

After `add-demo-host` every request runs to its answer in the foreground, and Ctrl+C ends the program. rmcp leaves the following of a task to the client: `get_task` and `cancel_task` exist, with no polling helper. A `subscriptions/listen` stream cannot change the set it follows. The server drops a stream that does not take a notification within 5 seconds, and expects the client to listen again.

## Decisions

### Tasks

- `DemoClient` declares `io.modelcontextprotocol/tasks` on 2026-07-28, so the server answers `convert_points` and `convert_file` with a task.
- `Connection` gains `get_task` and `cancel_task`. `Session` matches the task answer of `call_tool_once`. It prints `task <id>: working, Queued`, then reads the task every `pollIntervalMs`, or every 1000 ms when the task has none, until its status is terminal. It prints the task's line again whenever its status or status message differs from the last one printed, so the end shows as `task <id>: completed`, `failed` or `cancelled`.
- A completed task's `result` is the tool's result and is printed as a call's; a failed task prints its error; a cancelled one says so. Any other status keeps the host polling.
- A task's outcome is that of its result. A task that fails, or that another client cancels, fails the command; one the user cancels is cancelled.
- The waits are timer waits on tokio's clock, so the unit tests run them on paused time.

### Cancelling

- Each command runs with a cancellation token, which Ctrl+C triggers through tokio's `ctrl_c` while the command runs. At the prompt, rustyline reports Ctrl+C itself, and the line being typed is discarded. In the interactive session Ctrl+C no longer ends the program; `quit` and the end of input do. A one command cancelled with Ctrl+C ends the host with status 130, the shell's status for an interrupt.
- A request that is not a task is abandoned: its future is dropped. rmcp turns that into `notifications/cancelled` over stdio and over 2025-11-25 HTTP, and into a closed response stream over 2026-07-28 HTTP. The server cancels a batch job either way. The host prints `cancelled`.
- A task gets `tasks/cancel`, and the host keeps following it until its status is terminal. It shows the final status: `cancelled`, or `completed` when the job finished first. A second Ctrl+C stops the following and leaves the task to the server.
- A question asked during the call is cancelled by its own Ctrl+C, as before.
- `Cancellation` carries the two triggers, the first that cancels and the second that stops, over two `CancellationToken`s of `tokio-util`. The tests trigger it themselves.
- The stdio server starts in a process group of its own: `CREATE_NEW_PROCESS_GROUP` on Windows, `process_group(0)` elsewhere. In the host's group, Ctrl+C would also reach the server, which shuts down on it.

### Subscriptions

`Connection` gains `listen`, which returns the stream's notifications, and `subscribe` and `unsubscribe` for 2025-11-25. `Subscriptions`, a part of the session, keeps the set of followed URIs:

- **2026-07-28.** At connection it opens a stream with `resourcesListChanged`. On `subscribe` or `unsubscribe` it opens a stream with the new set and then cancels the old one, so no change falls between the two; a change both streams carry prints twice at most. A task reads the current stream and prints each notification. When the stream ends without being cancelled — the server dropped it, or rmcp's buffer overflowed — it prints that it listens again and opens a stream with the same set. Changes in between are not replayed.
- **2025-11-25.** `subscribe` sends `resources/subscribe` and `unsubscribe` sends `resources/unsubscribe`. `DemoClient`'s hooks print `notifications/resources/updated` and `notifications/resources/list_changed`, which the server sends every session from its handshake on.
- In both eras, `subscribe` for a URI already followed and `unsubscribe` for one not followed say so and send nothing. A URI the server refuses prints the error and stays out of the set. On 2026-07-28 the server refuses a URI by leaving it out of the acknowledgement: the host then drops the new stream, keeps the current one, and says that the server does not follow the URI.
- `Connection::listen` returns `Listening`: the acknowledged filter, and the notifications as a boxed stream of `futures`, which `RmcpConnection` makes from rmcp's `Subscription`, so that the reader is tested against a mock. A stream that fails ends like one the server ends. When opening it again fails, the host says so and waits for the next change of the set.
- As one command, `subscribe <uri>` follows that resource and prints its changes and the list changes until Ctrl+C, then exits with status 0. `unsubscribe` is refused there, since nothing is followed. Other one commands open no listen stream.
- A change is printed as `changed: location://places/<id>`, or `changed: the resource list`. The host does not read the resource; `read` does that.

### Printing while the user types

Notifications arrive while `read_line` waits for the user. `LineEditor` prints them through rustyline's external printer, above the prompt, and the line being typed stays as it was.

### Tests

- Unit tests of `Session` against mocks, on paused time:
	- a task followed at its interval, with each new status message printed once;
	- a completed task's result printed;
	- a failed and a cancelled task;
	- cancellation during a task: `tasks/cancel` is sent and the task is followed to `cancelled`;
	- cancellation during a call: the call is dropped and `cancelled` printed.
- Unit tests of `Subscriptions` against a mocked `Connection`:
	- the stream opened at connection;
	- a new stream opened before the old one is cancelled on `subscribe`;
	- a stream opened again after the server ends one;
	- `resources/subscribe` and `resources/unsubscribe` on 2025-11-25;
	- a URI already followed.
- `DemoClient` declares the Tasks extension on 2026-07-28 only.
- By hand: `samples/grid-1000.csv` in both eras, with and without Ctrl+C; a subscription in each era while a second demo host updates the place.
