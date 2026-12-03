## Why

The integration tests prove the MCP surface in-process, against a mocked service. The end-to-end group proves the stack from outside, but its few MCP requests are hand-written JSON sent with curl. Nothing yet drives the real stack with a real client over both transports in both eras. With the demo host's client in place, the end-to-end group can.

## What Changes

- `mcp/crates/location-demo/tests/e2e`: a test target that plain `cargo test` leaves out. Each scenario runs against four targets, through the demo host's `RmcpConnection` with a scripted `User`. The targets are the stack's container over Streamable HTTP and the packaged server over stdio, each with 2026-07-28 and 2025-11-25.
- The scenarios:
	- the server's identity and version;
	- tools with their results and errors;
	- the life of a place, its deletion confirmed;
	- the question for an ENU origin;
	- resources, templates, reads and completion;
	- prompts;
	- batch conversions with their tasks or progress, and their cancellation;
	- a file outside the allowed directories;
	- change notifications;
	- the map view's resource and the tools' metadata;
	- on 2025-11-25, logging, sampling and, over stdio, roots;
	- the packaged `location-demo` running a script of commands.
- `scripts/lib/test-stack.sh` runs the target once it has raised the stack and built `deploy/`. Its five curl requests go, since the tests check what they checked.
- `docs/development.md` describes the end-to-end group's new step.

## Impact

- `dev-environment` gains the MCP end-to-end tests.
- No new dependency. The end-to-end group already needed Cargo for `scripts/build.sh`; it now also compiles the demo host's tests.
