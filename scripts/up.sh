#!/usr/bin/env bash
# Builds the images and starts the stack: PostgreSQL, the location service and the MCP server.
#
#   scripts/up.sh
#
# Returns once every service is healthy. Running it again keeps the database volume and
# recreates the two app containers, which carry a fresh VERSION stamp on every run.

set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/lib/common.sh"
source "$REPO_ROOT/scripts/lib/version.sh"

is_windows() {
	case "$(uname -s)" in
		MINGW*|MSYS*|CYGWIN*) return 0 ;;
		*) return 1 ;;
	esac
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

# True when one of this project's containers publishes the port.
port_is_ours() {
	local published
	published="$(docker ps --filter "label=com.docker.compose.project=$COMPOSE_PROJECT" --format '{{.Ports}}')"
	grep -Eq "127\.0\.0\.1:$1->" <<<"$published"
}

preflight_ports() {
	local port busy=0
	for port in "${STACK_PORTS[@]}"; do
		port_is_ours "$port" && continue
		if port_is_excluded "$port"; then
			warn "port $port is inside a port range reserved by Windows (see 'netsh interface ipv4 show excludedportrange protocol=tcp')."
			busy=1
		elif port_is_listening "$port"; then
			warn "port $port is already in use on 127.0.0.1."
			busy=1
		fi
	done
	[[ "$busy" -eq 0 ]] || die "free the busy port(s) and run scripts/up.sh again."
}

require_docker
preflight_ports

version="$(compute_version)"
info "Building images for ${version%% *}"
compose build --build-arg "VERSION=$version"
info "Starting the stack"
compose up --detach --wait

info ""
info "Location service: http://127.0.0.1:$SERVICE_PORT"
info "MCP server:       http://127.0.0.1:$MCP_PORT/mcp"
info "PostgreSQL:       127.0.0.1:$DATABASE_PORT"
