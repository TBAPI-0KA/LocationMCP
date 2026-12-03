## Why

The README still calls the project work in progress. `docs/development.md`, the one guide, mixes running and testing the project with the reference of the MCP surface and the setup of Claude Code. A reader who wants to know what the server does, how it is built, how to connect a host and what to ask it has to dig through the scripts and the configuration to find out.

## What Changes

- `README.md`: what the prototype is and which MCP features it exercises, a quick start from `scripts/up.sh` to a first prompt in Claude Code, and a map of the documents. The work-in-progress line goes.
- `docs/architecture.md`:
	- the components, and how a request travels through them;
	- the server's crates and their seams;
	- the two protocol eras, and what the server keeps between requests in each;
	- the event stream behind subscriptions and batch progress;
	- the map view's build and embedding;
	- the deployment, native and in Compose;
	- the security baseline as built;
	- the test layers.
- `docs/mcp-features.md`: the MCP surface, feature by feature, for each protocol era and for clients that lack a capability. It covers tools, resources and subscriptions, batch conversions with tasks and progress, prompts and completion, questions to the user, the deprecated features, the map view, errors and cache hints. The reference sections of `docs/development.md` move here.
- `docs/client-setup.md`: connecting a host.
	- The stdio command, and the HTTP endpoint with its Host and Origin checks.
	- Claude Code, with both servers of `.mcp.json`, in both eras. This covers its prompt commands and what it shows of each feature.
	- The demo host.
	- MCPJam Inspector, for the map view.
	- VS Code, Cursor, Claude Desktop and MCP Inspector, configured as their documentation describes. These hosts are not run here, and the document says so.
- `docs/prompt-examples.md`: what to ask, by feature, and what the server does in response. In Claude Code, the examples are natural-language prompts and the MCP prompts, written in the command forms Claude Code accepts. For what Claude Code does not show, they use demo host commands.
- `docs/development.md` keeps the prerequisites, the layout, running the stack and the REST API, the deploy package, running from source, configuration, tests, versions and troubleshooting. Troubleshooting gains the Windows build that cannot replace a binary a host is running.
- The last commit of the stage: it also marks stage 5 done in `openspec/ROADMAP.md` and archives the umbrella `demo-host-and-docs`.

## Impact

- Documentation only: no code, configuration or behavior changes, so no spec delta (`skip_specs: true`).
- `docs/development.md` gets shorter. Its moved sections keep their content, updated where the stage changed it.
