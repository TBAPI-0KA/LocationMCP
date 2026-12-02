# syntax=docker/dockerfile:1
# Build context: the repository root (see compose.yaml).

# The map view, built to /src/artifacts/map-view/map.html; the server embeds it when it is compiled.
FROM oven/bun:1 AS view
WORKDIR /src/service
COPY service/ ./
RUN bun install --frozen-lockfile \
	&& bun run --cwd apps/map-view build

FROM rust:1-slim-trixie AS build
WORKDIR /src/mcp
COPY mcp/ ./
COPY --from=view /src/artifacts/map-view/ /src/artifacts/map-view/
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
	--mount=type=cache,target=/usr/local/cargo/git,sharing=locked \
	--mount=type=cache,target=/cache/target,sharing=locked \
	CARGO_TARGET_DIR=/cache/target cargo build --release --locked --bin location-mcp \
	&& install -D /cache/target/release/location-mcp /out/location-mcp
# Declared last: the stamp changes on every build and must not invalidate the layers above.
ARG VERSION=unknown
RUN printf '%s\n' "$VERSION" > /out/VERSION

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /out/ /app/
COPY config/location-mcp.docker.toml /app/location-mcp.toml
EXPOSE 43261
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --start-interval=1s --retries=3 \
	CMD ["/app/location-mcp", "--config", "/app/location-mcp.toml", "healthcheck"]
ENTRYPOINT ["/app/location-mcp", "--config", "/app/location-mcp.toml"]
CMD ["serve", "--transport", "http"]
