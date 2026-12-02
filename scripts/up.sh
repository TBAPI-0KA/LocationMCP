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
