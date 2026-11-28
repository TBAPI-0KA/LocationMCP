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
