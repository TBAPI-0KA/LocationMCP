# Location MCP

A prototype [Model Context Protocol](https://modelcontextprotocol.io) server, written in Rust, in front of a small location service: coordinate conversion between LLH, ECEF and ENU, geodesic measurements and saved places, built with Bun, TypeScript and PostgreSQL. The server speaks MCP revision 2026-07-28 and keeps clients of 2025-11-25 working, over stdio and Streamable HTTP.

The MCP side is the focus; the service stays plain REST. The project is built spec-first with OpenSpec, and a terminal host, the demo host, exercises what Claude Code does not show.

## MCP features

What the prototype exercises, each with its reference in [docs/mcp-features.md](docs/mcp-features.md):

- [Tools](docs/mcp-features.md#tools): eleven, with annotations and structured output.
- [Resources](docs/mcp-features.md#resources), with [change notifications](docs/mcp-features.md#change-notifications) through `subscriptions/listen` and `resources/subscribe`, and [completion](docs/mcp-features.md#completion).
- [Batch conversions](docs/mcp-features.md#batch-conversions) as tasks of the Tasks extension, or as a call with progress notifications.
- [Prompts](docs/mcp-features.md#prompts) with argument completion.
- [Questions to the user](docs/mcp-features.md#questions-to-the-user) through elicitation, in both protocol eras.
- The [deprecated features](docs/mcp-features.md#deprecated-features), sampling, roots and logging, for clients of 2025-11-25.
- The [map view](docs/mcp-features.md#the-map-view), an MCP Apps view.
- [Errors and cache hints](docs/mcp-features.md#errors-and-cache-hints).

## Quick start

You need Docker with Compose v2 and Git. Commands are run from the repository root in Bash; on Windows, use Git Bash.

```bash
scripts/up.sh
```

This builds the images and starts PostgreSQL, the location service (`http://127.0.0.1:43260`) and the MCP server (`http://127.0.0.1:43261/mcp`), all on 127.0.0.1. The first build takes a few minutes.

Start Claude Code at the repository root, because `.mcp.json` resolves its stdio paths from the directory it starts in:

```bash
claude
```

Approve the project's MCP servers when asked, then ask, for example, "How far is the Eiffel Tower from Big Ben, and in which direction?" or "Convert samples/capitals.csv to ECEF." The `location` server of `.mcp.json` is the stack's container.

To use the packaged binary over stdio, the `location-stdio` server, and to get the demo host, build the native package; it lands in `deploy/`:

```bash
scripts/build.sh
deploy/location-demo --config deploy/location-demo.local.toml --transport stdio
```

The demo host is a terminal MCP host without a model: it shows sampling, logging, completion, subscriptions, progress and tasks, in both protocol eras. `scripts/down.sh` stops the stack. Other hosts, the map view in MCPJam Inspector and protocol era 2025-11-25 are in [docs/client-setup.md](docs/client-setup.md).

## Documents

| Document                                           | What it holds                                                                                                   |
| -------------------------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| [docs/architecture.md](docs/architecture.md)       | How it is built and why: components, crates, the protocol eras, events, deployment, security, tests             |
| [docs/mcp-features.md](docs/mcp-features.md)       | What it offers over MCP, feature by feature, per protocol era and per missing capability                        |
| [docs/client-setup.md](docs/client-setup.md)       | Connecting a host: Claude Code, the demo host, MCPJam Inspector, VS Code, Cursor, Claude Desktop, MCP Inspector |
| [docs/prompt-examples.md](docs/prompt-examples.md) | What to ask, by feature, and what the server does in response                                                   |
| [docs/demo-host.md](docs/demo-host.md)             | Running and using the demo host                                                                                 |
| [docs/development.md](docs/development.md)         | Building, running, configuring and testing the project                                                          |
| [openspec/project.md](openspec/project.md)         | The project spec: the design baseline, security baseline and content rules                                      |
| [openspec/ROADMAP.md](openspec/ROADMAP.md)         | The stages                                                                                                      |

## License

[MIT](LICENSE)
