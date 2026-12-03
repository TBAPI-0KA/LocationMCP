# Client setup

How to connect an MCP host to Location MCP. What the server offers is in [mcp-features.md](mcp-features.md), what to ask it in [prompt-examples.md](prompt-examples.md), and how to build and run the stack in [development.md](development.md).

## Which hosts are verified

The project is verified with three hosts:

- **Claude Code**, in both protocol eras. It is the acceptance host for everything but the map view.
- **The [demo host](demo-host.md)**, `location-demo`, which sends the requests Claude Code does not, in both eras.
- **MCPJam Inspector**, for the map view.

VS Code, Cursor, Claude Desktop and MCP Inspector are configured below as their own documentation describes, with a link to it. They have not been run against this server, so a detail that differs from their documentation is theirs to settle, not this document's.

## Connection parameters

The server speaks MCP over two transports, which serve the same tools.

**stdio.** The host launches the packaged binary as a child process. `scripts/build.sh` assembles it in `deploy/`, and the command, relative to the repository root, is:

```bash
deploy/location-mcp --config deploy/location-mcp.local.toml serve --transport stdio
```

On Windows the binary is `deploy/location-mcp.exe`. The server speaks MCP on stdin and stdout and logs to stderr. The tools call the location service at `http://127.0.0.1:43260`, so the stack is up too (`scripts/up.sh`); the server starts without it, and its tools answer that the service is unavailable until it is. Relative paths in `--config` resolve against the host's working directory, so a host that starts the command elsewhere needs absolute paths. Inside the configuration, `[files] roots` resolves against the configuration file's directory: `../samples` reaches the repository's samples from `deploy/`.

**Streamable HTTP.** The stack's MCP container serves `http://127.0.0.1:43261/mcp`, published on 127.0.0.1 only and available after `scripts/up.sh`. There is no authorization. The endpoint checks two request headers against lists in `config/location-mcp.docker.toml`, the file the container uses:

- `Host` must be one of `allowed_hosts`: `localhost`, `127.0.0.1`, `::1` and the Compose service name `location-mcp`. A request under another name is answered with 403; one whose `Host` is malformed or missing, with 400.
- `Origin`, which browsers send and other clients do not, must be one of `allowed_origins`: `http://localhost:6274` and `http://127.0.0.1:6274`, the address of MCP Inspector's web client, and the endpoint's own `http://localhost:43261`, `http://127.0.0.1:43261` and `http://location-mcp:43261`. A request with another `Origin` is answered with 403; a request without one passes.

`config/location-mcp.local.toml`, which `deploy/` carries, has the same lists without the Compose name and the container's own origins, and binds `127.0.0.1:43261`, the stack's port: stop the container first to run `serve --transport http` natively.

A host that runs in a browser at another origin is refused by the `Origin` check; add its origin to `allowed_origins` in the configuration to use it.

On Windows, `scripts/build.sh` cannot replace a binary in `deploy/` while a host runs it, and Claude Code's `location-stdio` server is such a host. End the sessions that use the binary, or move the running file aside within the same volume, then build again.

## Claude Code

`.mcp.json` at the repository root declares two project servers:

- `location`: Streamable HTTP at `http://127.0.0.1:43261/mcp`, the stack's MCP container. Available after `scripts/up.sh`. Its `timeout` of 600000 ms lifts Claude Code's 60-second limit on an HTTP request, which a batch conversion answered as one call can exceed.
- `location-stdio`: the packaged binary, `deploy/location-mcp` with `deploy/location-mcp.local.toml`, launched by Claude Code over stdio. The file names the binary without an extension, and Claude Code launches it that way on Windows too. Available after `scripts/build.sh`; its tools call the stack's service on 127.0.0.1:43260, so the stack is up too.

Relative paths in `.mcp.json` resolve against the directory Claude Code is launched from, so start it from the repository root:

```bash
scripts/build.sh
scripts/up.sh
claude
```

On the first start Claude Code asks whether to use the servers of the project's `.mcp.json`; approve them. `/mcp` lists both servers with their state and tools; `claude mcp list` shows their state from the shell. Then ask for something the tools do, for example:

- "Convert latitude 48.8584, longitude 2.2945 to ECEF."
- "How far is the Eiffel Tower from Big Ben, and in which direction?"
- "Save the Eiffel Tower as a place tagged landmark, then list the places within 5 km of the Louvre."
- "Convert samples/capitals.csv to ECEF."

Claude Code negotiates protocol revision 2026-07-28 by default. To use 2025-11-25, with the initialize handshake and sessions, start it with `MCP_PROTOCOL_NEGOTIATION=legacy claude`; the tools answer the same. The variable belongs to Claude Code: the server reads no environment variables. Both servers of `.mcp.json` follow it, so each era is tried over each transport.

The MCP prompts are slash commands named after their server. Typed or pasted, `location`'s take either of these forms; the first is how the command menu lists them, `(MCP)` included, and the second is the form without the menu's label:

```text
/location:convert-file (MCP) samples/capitals.csv ecef
/mcp__location__convert-file samples/capitals.csv ecef
```

`/location:convert-file samples/capitals.csv ecef`, without `(MCP)`, is an unknown command. For the stdio server, the command is `/location-stdio:convert-file (MCP) samples/capitals.csv ecef`.

What Claude Code shows of each feature:

| Feature           | In Claude Code                                                                                                                                                                                                   |
| ----------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Tools             | Called by the model, with Claude Code's tool approval; `/mcp` lists them.                                                                                                                                        |
| Resources         | The listed places as `@` mentions; the model can list and read resources. No documented support for resource templates or subscriptions.                                                                         |
| Prompts           | Slash commands, in the two forms above. No documented argument completion.                                                                                                                                       |
| Batch conversions | On 2026-07-28 a task: the footer shows one MCP task while the job runs, and `/tasks` lists it with its status message. On 2025-11-25 one call that returns when the job ends. No documented display of progress. |
| Questions         | A dialog in the terminal, in both eras.                                                                                                                                                                          |
| Roots             | On 2025-11-25 only: the launch directory and the added directories, so `location-stdio` converts coordinate files below them.                                                                                    |
| Sampling, logging | No documentation.                                                                                                                                                                                                |
| The map view      | Not rendered: Claude Code does not render MCP Apps.                                                                                                                                                              |

Claude Code documents no support for completion or resource subscriptions, so the demo host shows them. On Windows, end the Claude Code sessions that use `location-stdio` before `scripts/build.sh` replaces `deploy/location-mcp.exe`, as above.

## The demo host

`location-demo` is a terminal host without a model: it sends every kind of request the server answers, in both eras and over both transports, and asks the user what the server asks. `scripts/build.sh` puts it in `deploy/` next to the server:

```bash
deploy/location-demo --config deploy/location-demo.local.toml --transport stdio
deploy/location-demo --config deploy/location-demo.local.toml --transport http --protocol 2025-11-25
```

Its options, commands and output are in [demo-host.md](demo-host.md).

## MCPJam Inspector: the map view

Claude Code does not render the map. MCPJam Inspector does, and the map is verified there, in MCPJam Inspector 3.27, which connects with the initialize handshake of 2025-11-25. Hosts that render MCP Apps and reach a local server include MCPJam Inspector, the basic-host of the MCP Apps extension and VS Code with Copilot Chat. To try the view in MCPJam Inspector:

1. Raise the stack with `scripts/up.sh`.
2. Start the inspector with `npx @mcpjam/inspector@latest`. It prints its address with a sign-in token; keep that link private.
3. Connect a server over Streamable HTTP at `http://127.0.0.1:43261/mcp`.
4. Open the Playground, pick a place tool in its tool panel, for example `list_places`, and run it: the result opens in the map, rendered as a host renders it, without a model. The Tools page shows the raw result only.

MCPJam Inspector ends a call after 10 seconds, so `samples/grid-1000.csv`, which the stack converts in about 20, cannot finish there; `convert_points` with more than 100 points shows the read through the host within that time. It also caps the views open at once, each run opening one per client pane: when it answers that it could not open the app, clear the Playground's chat.

What the view draws and asks of its host is in [The map view](mcp-features.md#the-map-view).

## Hosts not run here

The configurations below follow each host's own documentation, which was read for this document and is linked in each section. None of the hosts was run against this server. `<repository>` stands for the absolute path of the repository root; on Windows the binary is `location-mcp.exe`. Whatever the host, the stack must be up for the tools to work, and the stdio configurations need `scripts/build.sh` first.

### VS Code

[GitHub Copilot's MCP documentation for VS Code](https://code.visualstudio.com/docs/copilot/customization/mcp-servers) describes two formats, and its reference is [MCP configuration](https://code.visualstudio.com/docs/agents/reference/mcp-configuration). The workspace file `.vscode/mcp.json`, with a top-level `servers`, belongs to the editor-managed format, which the documentation calls deprecated for the Local harness and no longer recommends for new Copilot configurations. The portable format, with a top-level `mcpServers`, takes a workspace `.mcp.json` or the user file `~/.copilot/mcp-config.json`.

`.vscode/mcp.json`, stdio:

```json
{
	"servers": {
		"location": {
			"type": "stdio",
			"command": "${workspaceFolder}/deploy/location-mcp.exe",
			"args": [
				"--config", "${workspaceFolder}/deploy/location-mcp.local.toml",
				"serve", "--transport", "stdio"
			],
			"cwd": "${workspaceFolder}"
		}
	}
}
```

Without `.exe` on macOS and Linux. Streamable HTTP:

```json
{
	"servers": {
		"location": {
			"type": "http",
			"url": "http://127.0.0.1:43261/mcp"
		}
	}
}
```

The portable form takes the same fields under `mcpServers`; with absolute paths, since the documentation names no variable for the workspace path there and no `cwd` in a workspace `.mcp.json`:

```json
{
	"mcpServers": {
		"location": {
			"type": "stdio",
			"command": "<repository>/deploy/location-mcp.exe",
			"args": ["--config", "<repository>/deploy/location-mcp.local.toml", "serve", "--transport", "stdio"]
		}
	}
}
```

Its HTTP form is `{"mcpServers": {"location": {"type": "http", "url": "http://127.0.0.1:43261/mcp"}}}`. In the command palette, `MCP: List Servers` shows a server's state and its output, and `MCP: Reset Trust` resets the trust prompt; a workspace in Restricted Mode does not start servers from its workspace files.

The documentation lists tools, elicitation, MCP Apps (marked experimental) and sampling as supported. It does not say on the pages read whether prompts, resources or roots are supported, which protocol revision VS Code negotiates, how relative paths in `command` resolve, or what a Windows `.exe` needs.

### Cursor

Cursor's documentation address, `cursor.com/docs`, answered with redirects to a page of another site, `docs.grok.com`, titled for a different product, which documents the same file locations and syntax. This document therefore states what that page says as Cursor-compatible and nothing more; check it against the installed Cursor. The project file is `.cursor/mcp.json`, the global file `~/.cursor/mcp.json` (`%USERPROFILE%\.cursor\mcp.json` on Windows).

stdio:

```json
{
	"mcpServers": {
		"location": {
			"type": "stdio",
			"command": "${workspaceFolder}/deploy/location-mcp.exe",
			"args": [
				"--config", "${workspaceFolder}/deploy/location-mcp.local.toml",
				"serve", "--transport", "stdio"
			]
		}
	}
}
```

`${workspaceFolder}` is the folder that holds `.cursor/mcp.json`, so the global file needs absolute paths. Streamable HTTP, whose transport the page detects by itself:

```json
{
	"mcpServers": {
		"location": {
			"url": "http://127.0.0.1:43261/mcp"
		}
	}
}
```

The page lists tools, prompts, resources, roots, elicitation and MCP Apps as supported, and does not mention sampling. It says nothing of `cwd`, timeouts, the protocol revision negotiated or Windows specifics. Tool approval is required by default.

### Claude Desktop

Claude Desktop reads local servers from `claude_desktop_config.json`: Settings, Developer, Edit Config, then a full restart. The file is `%APPDATA%\Claude\claude_desktop_config.json` on Windows, `~/Library/Application Support/Claude/claude_desktop_config.json` on macOS and `~/.config/Claude/claude_desktop_config.json` on Linux. The documentation, [Connect to local MCP servers](https://modelcontextprotocol.io/docs/develop/connect-local-servers), asks for absolute paths:

```json
{
	"mcpServers": {
		"location": {
			"command": "<repository>\\deploy\\location-mcp.exe",
			"args": [
				"--config", "<repository>\\deploy\\location-mcp.local.toml",
				"serve", "--transport", "stdio"
			]
		}
	}
}
```

On macOS and Linux the paths use `/` and the binary has no `.exe`. Servers appear under "Add files, connectors, and more" and "Connectors"; `mcp-server-location.log` in the logs folder (`%APPDATA%\Claude\logs` on Windows) holds the server's stderr.

stdio is the path for this server. Custom connectors, which [Anthropic's support article](https://support.claude.com/en/articles/11175166-getting-started-with-custom-connectors-using-remote-mcp) describes, are reached from Anthropic's cloud and need an `https://` URL that is reachable from the internet; the documentation says they cannot reach local or private servers, so `http://127.0.0.1:43261/mcp` cannot be added as one. The documentation does not describe `url` entries in `claude_desktop_config.json`. The documentation read does not say whether Claude Desktop supports elicitation, sampling or roots, or which protocol revision it negotiates.

### MCP Inspector

[MCP Inspector](https://modelcontextprotocol.io/docs/tools/inspector) (`@modelcontextprotocol/inspector`, Node 22.23.4 or later per its README; see the [repository](https://github.com/modelcontextprotocol/inspector)) has a web client, `--cli` and `--tui`. It starts the web client on port 6274, which is the origin `allowed_origins` lists, and prints an address with a per-launch token; open that address. Its protocol era is chosen per server: `legacy` (the default, plain `initialize`, so 2025-11-25), `auto` and `modern` (pins 2026-07-28), so try the server with `legacy` and with `modern`.

```bash
npx @modelcontextprotocol/inspector --server-url http://127.0.0.1:43261/mcp --transport http
```

A catalog or session file, passed with `--catalog` or `--config`, holds both transports; `cwd` is supported, so it is set:

```json
{
	"mcpServers": {
		"location-stdio": {
			"type": "stdio",
			"command": "<repository>/deploy/location-mcp.exe",
			"args": ["--config", "deploy/location-mcp.local.toml", "serve", "--transport", "stdio"],
			"cwd": "<repository>"
		},
		"location-http": {
			"type": "http",
			"url": "http://127.0.0.1:43261/mcp",
			"protocolEra": "auto"
		}
	}
}
```

The CLI mode runs one request. Its own `--config` option clashes with the server's, so the stdio command goes through the file above (`--config ./mcp.json --server location-stdio`), and the HTTP form is direct:

```bash
npx @modelcontextprotocol/inspector --cli --transport http --server-url http://127.0.0.1:43261/mcp --method tools/list
```

The Inspector's backend, not the browser, calls the server; the documentation does not say whether it sends an `Origin` header, and a request without one passes the server's check, as do the two origins of port 6274. It documents tools, prompts, resources, subscriptions, tasks, logging, MCP Apps, elicitation, sampling and roots.
