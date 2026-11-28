## 1. Images

- [ ] 1.1 `.dockerignore`
- [ ] 1.2 `service/Dockerfile`: bundle, non-root distroless runtime, health check
- [ ] 1.3 `mcp/Dockerfile`: cache mounts, non-root distroless runtime, `healthcheck`
- [ ] 1.4 `config/location-service.docker.toml` and `config/location-mcp.docker.toml`

## 2. Stack

- [ ] 2.1 `compose.yaml`: project name, both apps, start order, health checks, 127.0.0.1-only ports

## 3. Scripts

- [ ] 3.1 `scripts/lib/version.sh`
- [ ] 3.2 `scripts/up.sh` with prerequisites and port pre-flight
- [ ] 3.3 `scripts/down.sh` with `--purge`
- [ ] 3.4 `scripts/build.sh` assembling `deploy/`
- [ ] 3.5 `--e2e` group in `scripts/test.sh` and the stack smoke-test module `scripts/lib/test-stack.sh`

## 4. Verification

- [ ] 4.1 From a clean Docker state, `scripts/test.sh --e2e` passes
- [ ] 4.2 `scripts/build.sh` produces a clean `deploy/`, and its binary answers a stdio discover request
- [ ] 4.3 A full `scripts/test.sh` run passes
