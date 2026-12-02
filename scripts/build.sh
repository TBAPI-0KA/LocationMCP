#!/usr/bin/env bash
# Builds the MCP server natively in release mode and assembles deploy/ for stdio hosts.
#
#   scripts/build.sh
#
# deploy/ holds the binary, its local configuration and VERSION. The service ships as an image only.

set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/lib/common.sh"
source "$REPO_ROOT/scripts/lib/version.sh"

require_cmd cargo "Install Rust stable from https://rustup.rs"

version="$(compute_version)"
build_map_view
info "Building location-mcp ${version%% *}"
(cd "$REPO_ROOT/mcp" && cargo build --release --locked --bin location-mcp)

binary="$REPO_ROOT/artifacts/cargo/release/location-mcp"
[[ -f "$binary" ]] || binary="$binary.exe"
[[ -f "$binary" ]] || die "the release binary was not found under artifacts/cargo/release."

deploy="$REPO_ROOT/deploy"
rm -rf "$deploy"
mkdir -p "$deploy"
cp "$binary" "$deploy/"
cp "$REPO_ROOT/config/location-mcp.local.toml" "$deploy/"
printf '%s\n' "$version" > "$deploy/VERSION"

leaked="$(deploy_leaks "$deploy")"
[[ -z "$leaked" ]] || die "deploy/ must not hold sources, debug symbols or source maps:
$leaked"

info "Deploy package ready: $deploy"
