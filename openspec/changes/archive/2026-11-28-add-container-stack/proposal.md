## Why

The roadmap promises one command that raises the whole project. This change packages both apps as images, completes the Compose stack, and adds the scripts that start, stop and package it, with every artifact stamped by the commit it came from.

## What Changes

- `service/Dockerfile`: a Bun build stage that bundles the service, and an `oven/bun:1-distroless` runtime.
- `mcp/Dockerfile`: a `rust:1-slim` build stage with BuildKit cache mounts, and a `gcr.io/distroless/cc-debian13:nonroot` runtime that serves Streamable HTTP by default and stdio on request (`docker run -i`).
- Both images run as non-root, carry `VERSION` and their Docker configuration, and have health checks that need no shell.
- `compose.yaml` gains `location-service` and `location-mcp` with start order and health checks; every port is published on 127.0.0.1 only.
- `config/location-service.docker.toml` and `config/location-mcp.docker.toml`.
- `scripts/up.sh`: prerequisites and port pre-flight, build, start, wait for health, print the endpoints. `scripts/down.sh`: stop, and with `--purge` drop the database volume. `scripts/build.sh`: a native release build of the MCP server into `artifacts/`, packaged into `deploy/` for stdio hosts.
- `scripts/test.sh --e2e`: raises the stack and checks it from outside.
- `.dockerignore` limits the build context to what the images need.
- `docs/development.md`: prerequisites, running the stack and the apps, configuration, tests and troubleshooting, linked from the README.

## Impact

- `dev-environment` gains the stack lifecycle, port pre-flight, exposure rules, version stamping, the deploy package and the end-to-end group.
- Running the project needs only Docker with Compose.
