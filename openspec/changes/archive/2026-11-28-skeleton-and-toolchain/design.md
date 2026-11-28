## Context

Stage 1 lays down everything the domain stages need and nothing they don't: no domain endpoint, no MCP tool. Decisions that belong to one workspace live in the design of its change; this file holds the ones that cut across.

## Decisions

### Commit order

The service workspace comes first, because it brings the Compose database the integration tests need. The MCP workspace follows. The container stack closes the stage, because it packages both apps.

### Configuration files

`config/<app>.<environment>.toml`, with three environments: `local` for an app run on the host against the Compose database, `test` for integration tests, and `docker`, baked into the images. Every app takes its file from `--config`, and no app has a default path.

### Ports and binding

Ports 43260–43262, as in the project spec. Apps run on the host bind 127.0.0.1; inside containers they bind 0.0.0.0, and Compose publishes the ports on 127.0.0.1 only.

### VERSION

One line — the commit and the UTC build time — kept next to each app's entry point; apps report `dev` when it is absent. `add-container-stack` defines who writes it.

### Toolchains

Development needs Docker, Bun 1.x and Rust stable, nothing else. `mcp/rust-toolchain.toml` makes rustup provide rustfmt and Clippy for stable. One exception to the versions policy: TypeScript stays on its 6.0 line, for the reason given in the design of `add-service-workspace`.

### Specs in this stage

The three changes only add requirements, except that `add-container-stack` extends the test entry point that `add-service-workspace` introduces. `dev-environment` grows across all three commits.
