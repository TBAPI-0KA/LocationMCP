# syntax=docker/dockerfile:1
# Build context: the repository root (see compose.yaml).

FROM oven/bun:1 AS build
WORKDIR /src/service
COPY service/ ./
RUN bun install --frozen-lockfile
# Bundled whole, optional TypeORM drivers included where they resolve; the e2e group proves the bundle starts.
RUN mkdir -p /out \
	&& bun build --target bun --outdir /out apps/location-service/src/main.ts
# Declared last: the stamp changes on every build and must not invalidate the layers above.
ARG VERSION=unknown
RUN printf '%s\n' "$VERSION" > /out/VERSION

FROM oven/bun:1-distroless
COPY --from=build /out/ /app/
COPY config/location-service.docker.toml /app/location-service.toml
USER 65532:65532
EXPOSE 43260
HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --start-interval=1s --retries=3 \
	CMD ["/usr/local/bin/bun", "-e", "const response = await fetch('http://127.0.0.1:43260/health'); process.exit(response.ok ? 0 : 1);"]
ENTRYPOINT ["/usr/local/bin/bun", "/app/main.js", "--config", "/app/location-service.toml"]
