# Shared helpers, sourced by every script in scripts/. Portable across Bash on Linux and
# macOS and Git Bash on Windows: no GNU-only options.

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

info() {
	printf '%s\n' "$*" >&2
}

warn() {
	printf 'warning: %s\n' "$*" >&2
}

die() {
	printf 'error: %s\n' "$*" >&2
	exit 1
}

# require_cmd <command> <hint>
require_cmd() {
	command -v "$1" >/dev/null 2>&1 || die "'$1' is required but was not found. $2"
}

require_docker() {
	require_cmd docker "Install Docker: https://docs.docker.com/get-docker/"
	docker compose version >/dev/null 2>&1 \
		|| die "Docker Compose v2 ('docker compose') is required but was not found."
	docker info >/dev/null 2>&1 \
		|| die "Docker is not running: the daemon is not reachable. Start Docker and try again."
}

compose() {
	docker compose --file "$REPO_ROOT/compose.yaml" "$@"
}

is_windows() {
	case "$(uname -s)" in
		MINGW*|MSYS*|CYGWIN*) return 0 ;;
		*) return 1 ;;
	esac
}

# Builds the map view into artifacts/map-view/map.html, which the MCP server embeds when it is compiled:
# every cargo build needs it first.
build_map_view() {
	require_cmd bun "Install Bun 1.x: https://bun.sh"
	info "Building the map view"
	(cd "$REPO_ROOT/service" && bun install --frozen-lockfile && bun run --cwd apps/map-view build)
}

# True when something accepts connections on the port. A connection attempt is the one check
# that behaves the same on every platform: netstat on Windows does not list every listener.
port_is_listening() {
	(exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null
}

# True when the port lies inside a range Windows reserves (Hyper-V, WSL, Docker).
port_is_excluded() {
	is_windows || return 1
	local ranges
	ranges="$(netsh interface ipv4 show excludedportrange protocol=tcp 2>/dev/null | tr -d '\r' || true)"
	awk -v port="$1" '$1 ~ /^[0-9]+$/ && $2 ~ /^[0-9]+$/ && port + 0 >= $1 + 0 && port + 0 <= $2 + 0 { found = 1 } END { exit !found }' <<<"$ranges"
}

# The Compose project (compose.yaml keeps its own `name:`) and the ports the stack publishes on 127.0.0.1.
COMPOSE_PROJECT="location-mcp"
SERVICE_PORT=43260
MCP_PORT=43261
DATABASE_PORT=43262
STACK_PORTS=("$SERVICE_PORT" "$MCP_PORT" "$DATABASE_PORT")

# deploy_leaks <dir>: prints the sources, debug symbols and source maps found below a deploy package.
deploy_leaks() {
	find "$1" \( -name '*.pdb' -o -name '*.map' -o -name '*.rs' -o -name '*.ts' \)
}
