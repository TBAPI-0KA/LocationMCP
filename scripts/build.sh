#!/usr/bin/env bash
# Builds the MCP server and the demo host natively in release mode and assembles deploy/ for stdio
# hosts.
#
#   scripts/build.sh
#
# deploy/ holds both binaries, their local configurations and VERSION. The service ships as an image
# only.

set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/lib/common.sh"
source "$REPO_ROOT/scripts/lib/version.sh"

require_cmd cargo "Install Rust stable from https://rustup.rs"

version="$(compute_version)"
build_map_view
info "Building location-mcp and location-demo ${version%% *}"
(cd "$REPO_ROOT/mcp" && cargo build --release --locked --bin location-mcp --bin location-demo)

# release_binary <name>: the path of a release binary, with .exe on Windows.
release_binary() {
	local binary="$REPO_ROOT/artifacts/cargo/release/$1"
	[[ -f "$binary" ]] || binary="$binary.exe"
	[[ -f "$binary" ]] || die "the release binary $1 was not found under artifacts/cargo/release."
	printf '%s\n' "$binary"
}

server="$(release_binary location-mcp)"
demo="$(release_binary location-demo)"

deploy="$REPO_ROOT/deploy"
rm -rf "$deploy"
mkdir -p "$deploy"
cp "$server" "$demo" "$deploy/"
cp "$REPO_ROOT/config/location-mcp.local.toml" "$REPO_ROOT/config/location-demo.local.toml" "$deploy/"
printf '%s\n' "$version" > "$deploy/VERSION"

leaked="$(deploy_leaks "$deploy")"
[[ -z "$leaked" ]] || die "deploy/ must not hold sources, debug symbols or source maps:
$leaked"

info "Deploy package ready: $deploy"
