## Decisions

### Images

- **location-service**: `oven/bun:1` installs the workspace from the frozen lockfile and bundles the app with `bun build --target bun`, without source maps; `oven/bun:1-distroless` runs the bundle as a non-root user. The health check runs `bun -e` with a `fetch` of `/health`, since the runtime has no shell.
- **location-mcp**: `rust:1-slim` (Debian trixie) builds with `cargo build --release --locked` and cache mounts for the registry, git checkouts and the target directory; `gcr.io/distroless/cc-debian13:nonroot`, whose glibc matches trixie, runs the binary as uid 65532. `ENTRYPOINT` is the binary with its baked configuration and `CMD` is `serve --transport http`, so `docker run -i … serve --transport stdio` gives stdio hosts the same image. The health check is `location-mcp healthcheck`.
- Both images build from the repository root and bake their Docker configuration in, so an image runs on its own: no bind mounts and no Windows path translation.
- `.dockerignore` is an allowlist: the context holds only `service/`, `mcp/` and `config/`, minus dependency folders and `mcp/rust-toolchain.toml` — with the toolchain file, rustup would install a toolchain on every build instead of using the image's stable one.

### VERSION

One line: the commit from `git describe --always --dirty` and the UTC build time in ISO 8601, separated by a space. `scripts/lib/version.sh` computes it. `up.sh` passes it to the image builds as a build argument, and the Dockerfiles write it next to the entry point; `build.sh` writes it into `deploy/`. The build argument is declared just before the file is written, so the dependency and compile layers stay cached, and the app containers are recreated on every `up.sh` because the stamp changes; the database volume and its contents survive.

### Compose

- A fixed project name, so containers, network and volume are named the same from any checkout folder, and fixed image names without tags.
- Start order: PostgreSQL healthy, then the location service healthy, then the MCP server.
- Ports `127.0.0.1:43260`, `127.0.0.1:43261` and `127.0.0.1:43262` (to 5432 inside).
- Health checks use `start_interval`, so `docker compose up --wait` returns as soon as the services are ready.
- The PostgreSQL credentials stay inline in `environment` — the documented exception to the configuration rule — and match the TOML files.

### Scripts

- `up.sh` checks that Docker and Compose v2 are present and the daemon is running; that ports 43260–43262 are free on 127.0.0.1 or held by this project's containers, and on Windows outside the excluded port ranges `netsh` reports. It builds with the `VERSION` argument, runs `docker compose up --detach --wait` and prints the endpoints.
- `down.sh` runs `docker compose down`; `--purge` adds `--volumes`.
- `build.sh` runs `cargo build --release` into `artifacts/cargo` and assembles `deploy/` from the binary, `config/location-mcp.local.toml` and `VERSION`; it fails if a `.pdb`, a source map or a source file would land there. The service ships as an image only.
- Under Git Bash, Docker commands that take container paths run with `MSYS_NO_PATHCONV=1`.
- The end-to-end group is a Bash smoke test: raise the stack, check health, versions, port bindings and non-root users, provoke the port pre-flight with a dummy listener, check that both apps stop with exit code 0, and leave the stack as it was found. Stage 5 adds MCP-level end-to-end tests to the same group.

## Risks

- TypeORM requires optional database drivers dynamically. Whatever `bun build` cannot resolve is marked external, and the end-to-end group proves the bundle starts and reaches the database.
