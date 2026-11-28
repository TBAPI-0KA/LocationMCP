## Context

The first code in `mcp/`. rmcp 3.12 implements MCP 2026-07-28 and keeps clients of earlier revisions on sessions. A probe confirmed both eras over stdio, Streamable HTTP and an in-process transport, along with the Host and Origin checks described below.

## Decisions

### Workspace

A virtual workspace (resolver 3, edition 2024) with `crates/location-mcp-server` and `crates/location-mcp`. Versions live in `[workspace.dependencies]`. `[workspace.lints]` sets the `rust` lints and the Clippy `all` and `pedantic` groups to warn, every crate inherits them, and `scripts/test.sh` denies warnings. There is no `rust-version`, so resolver 3 locks for the toolchain in use — the latest stable. `rust-toolchain.toml` pins channel `stable` with rustfmt and Clippy; `rustfmt.toml` sets `hard_tabs` and Unix newlines. `.cargo/config.toml` sends build output to `../artifacts/cargo`; Cargo resolves that path from the folder that holds `.cargo/`.

### Library and binary

The library owns the handler, `LocationMcpServer`, so the binary and the in-process tests share it. The binary is the composition root: arguments, configuration, logging, transport, shutdown.

### Server identity and protocol eras

`get_info` builds the `ServerConfig` with explicit server info — name `location-mcp`, a title, the version — and instructions; without explicit info rmcp reports its own name and version. Capabilities stay empty until stage 3. The server keeps rmcp's full list of known protocol versions: 2026-07-28 is served statelessly, and every earlier revision takes the legacy path that stage 3's deprecated features will use.

### Transports

- **stdio**: `serve(stdio())`; tracing writes to stderr only.
- **Streamable HTTP**: `StreamableHttpService` with `LocalSessionManager`, nested at `/mcp` in an axum router next to `GET /health`. `StreamableHttpServerConfig` keeps legacy session mode on — clients of earlier revisions get `Mcp-Session-Id`, while 2026-07-28 requests are stateless regardless — and takes the host and origin allowlists from configuration and the shutdown token. Replies stay SSE-framed, the default, because stage 3 streams progress on responses. The service factory clones one prebuilt handler, since stateless mode calls it per request.
- **Allowlists**: Origin checking is always enforced; with an empty list every `Origin` is refused. Requests without an `Origin` header — non-browser clients — pass, as the specification intends. Origin entries carry explicit ports (for example `http://localhost:6274`, or `:*`), because rmcp treats a portless entry as any port and warns about it. The local configuration allows loopback hosts and the MCP Inspector's origin; the Docker configuration adds the Compose service name.
- **Request limits**: rmcp collects a POST body itself, so axum's `DefaultBodyLimit`, which binds only axum's extractors, never applies; rmcp refuses a body above its `max_request_body_bytes`, 4 MiB unless set, with 413, but reads it without a deadline. A middleware therefore receives every body first, within `[http] max_body_bytes` and `receive_timeout_ms`, answering 413 or 408, and rmcp gets the same limit. `axum::serve` takes no configuration, so the transport serves hyper's HTTP/1 connections itself, with `receive_timeout_ms` as their header read timeout, which also closes a connection left idle that long, and with hyper-util's graceful shutdown. Responses are never timed, so a stream stays open as long as it needs.

### Configuration

TOML through serde with `deny_unknown_fields`; every key is required, and the path comes from the required global `--config` (clap cannot mark a global argument required, so the binary checks it right after parsing). An empty `allowed_hosts` is rejected, because rmcp would accept every `Host`, and so is a zero `max_body_bytes` or `receive_timeout_ms`. Sections: `[http]` (`bind`, `allowed_hosts`, `allowed_origins`, `shutdown_grace_ms`, and the request limits `max_body_bytes` and `receive_timeout_ms`, 1 MiB and 30 s in the shipped files) and `[log]` (filter directive, format `text` or `json`). The filter is parsed from the file, never from `RUST_LOG`; the default silences rmcp's per-request lines (`info,rmcp=warn`). The location service URL arrives in stage 3.

### Version

The version is the commit recorded in the `VERSION` file next to the executable, or `dev` when there is none — which is the case for every run from `artifacts/`.

### Health check and shutdown

`GET /health` returns 200 with the version. `location-mcp healthcheck` requests it at the configured bind address and exits 0 on 200; it is the container health check, since the distroless runtime has no shell or curl. Ctrl-C and SIGTERM cancel one `CancellationToken`. SIGTERM needs an explicit handler, because as PID 1 in a container the process gets no default action. axum shuts down gracefully, rmcp closes sessions through the same token, and stdio ends when stdin closes or the token fires.

### Tests

- Unit: configuration parsing and errors, `VERSION` parsing.
- In-process: an rmcp client over `tokio::io::duplex`, once with `ClientLifecycleMode::Initialize` pinned to 2025-11-25 and once with `Discover` for 2026-07-28, asserting the negotiated version and the identity.
- HTTP: the router on an ephemeral port — allowed and foreign `Origin`, foreign `Host`, a body above the limit, stalled headers and a stalled body, a stream that outlives the receive timeout, a legacy session, a stateless request, `/health`, the `healthcheck` subcommand, shutdown with an open stream.
- stdio: the built binary answering a discover request with nothing but JSON-RPC on stdout.

## Dependencies

| Crate | Why |
|---|---|
| `rmcp` | Official MCP SDK serving both protocol eras. Default features off — `chrono` carries RUSTSEC-2026-0543 — with `server`, `macros`, `base64`, `transport-io` and `transport-streamable-http-server` on; tests add `client` |
| `tokio` | Multi-threaded async runtime |
| `tokio-util` | `CancellationToken` for shutdown |
| `axum` | HTTP router hosting `/mcp` and `/health` |
| `hyper`, `hyper-util` | HTTP/1 connections served directly, with the header read timeout that `axum::serve` cannot set, and shut down gracefully |
| `http-body-util` | Receiving a request body within the size limit |
| `clap` | Subcommands and `--config` |
| `serde`, `toml` | Configuration file |
| `tracing`, `tracing-subscriber` | Structured logs to stderr, filter from configuration |
| `thiserror`, `anyhow` | Typed errors in the library, error context in the binary |
| `reqwest` (default features off) | The `healthcheck` request over plain HTTP, without a TLS stack; stage 3 reuses it for the REST client |
| `serde_json` | JSON bodies and replies in the tests |
| `tempfile` | Temporary configuration and `VERSION` files in the tests |

## Risks

- `allowed_hosts` defaults to loopback only, so every other name a client uses — such as the Compose service name — must be configured, or its requests fail with 403.
