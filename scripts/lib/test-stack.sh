# End-to-end smoke test of the Compose stack: sourced by scripts/test.sh.

register_suite stack

STACK_MARKER_TABLE="e2e_marker"
STACK_WAS_RUNNING=""
STACK_LISTENER_RUNNING=""
STACK_FAILURES=0

# stack_check <description> <command...>: reports the result and counts a failure, so one run shows every failed check; stack_e2e fails at the end.
stack_check() {
	local description="$1"
	shift
	if "$@"; then
		info "  ok    $description"
	else
		info "  FAIL  $description"
		STACK_FAILURES=$((STACK_FAILURES + 1))
	fi
}

stack_psql() {
	compose exec -T postgres psql --username=location --dbname=location "$@"
}

stack_port_answers() {
	curl --silent --max-time 1 "http://127.0.0.1:$1/" >/dev/null 2>&1
}

# The listener is asked to exit over HTTP: killing the PID of a background `bun` is not enough
# where `bun` is a launcher shim (Windows). It also gives up on its own after a minute.
stack_stop_listener() {
	if [[ -n "$STACK_LISTENER_RUNNING" ]]; then
		curl --silent --max-time 2 http://127.0.0.1:$MCP_PORT/stop >/dev/null 2>&1 || true
		wait 2>/dev/null || true
		STACK_LISTENER_RUNNING=""
	fi
}

# Puts the stack back the way stack_e2e found it, whatever happened in between.
stack_restore() {
	stack_stop_listener
	if compose ps --status running --services | grep -qx postgres; then
		stack_psql --command "DROP TABLE IF EXISTS $STACK_MARKER_TABLE" >/dev/null 2>&1 || true
	fi
	if grep -qx location-mcp <<<"$STACK_WAS_RUNNING"; then
		info "Restoring the stack: up"
		"$REPO_ROOT/scripts/up.sh"
	elif grep -qx postgres <<<"$STACK_WAS_RUNNING"; then
		info "Restoring the stack: PostgreSQL only"
		compose down >/dev/null
		compose up --detach --wait postgres >/dev/null
	else
		info "Restoring the stack: down"
		compose down >/dev/null
	fi
}

stack_preflight_rejects_busy_port() {
	local output attempt
	bun -e 'Bun.serve({ hostname: "127.0.0.1", port: '"$MCP_PORT"', fetch: (request) => { if (new URL(request.url).pathname === "/stop") { setTimeout(() => process.exit(0), 50); } return new Response("busy"); } }); await Bun.sleep(60000); process.exit(0);' &
	STACK_LISTENER_RUNNING=1
	for attempt in 1 2 3 4 5 6 7 8 9 10; do
		stack_port_answers "$MCP_PORT" && break
		sleep 0.5
	done
	stack_port_answers "$MCP_PORT" || { info "the dummy listener did not start"; return 1; }
	if output="$("$REPO_ROOT/scripts/up.sh" 2>&1)"; then
		info "up.sh succeeded while port $MCP_PORT was taken"
		return 1
	fi
	stack_stop_listener
	grep -q "$MCP_PORT" <<<"$output" || { info "$output"; return 1; }
	if grep -q "Building images" <<<"$output"; then
		info "up.sh started building before the pre-flight failed"
		return 1
	fi
}

stack_reports_version() {
	local expected="$1" health mcp_health
	health="$(curl --silent --fail --max-time 5 http://127.0.0.1:$SERVICE_PORT/health)" || return 1
	grep -q "\"version\":\"$expected\"" <<<"$health" \
		|| { info "service /health: $health (expected $expected)"; return 1; }
	mcp_health="$(curl --silent --fail --max-time 5 http://127.0.0.1:$MCP_PORT/health)" || return 1
	[[ "$mcp_health" == "$expected" ]] || { info "MCP /health: $mcp_health (expected $expected)"; return 1; }
}

stack_ports_on_loopback_only() {
	local published count others
	published="$(docker ps --filter "label=com.docker.compose.project=$COMPOSE_PROJECT" --format '{{.Ports}}' \
		| tr ',' '\n' | grep -e '->' | sed 's/^ *//')"
	count="$(grep -c '^127\.0\.0\.1:' <<<"$published" || true)"
	others="$(grep -v '^127\.0\.0\.1:' <<<"$published" || true)"
	[[ "$count" -eq ${#STACK_PORTS[@]} && -z "$others" ]] || { info "published ports: $published"; return 1; }
}

stack_runs_as_non_root() {
	local service user
	for service in location-service location-mcp; do
		user="$(docker inspect --format '{{.Config.User}}' "$(compose ps -q "$service")")" || return 1
		case "$user" in
			""|0|0:*|root|root:*) info "$service runs as '${user:-root}'"; return 1 ;;
		esac
	done
}

stack_samples_are_read_only() {
	local writable
	writable="$(docker inspect --format '{{range .Mounts}}{{if eq .Destination "/workspace/samples"}}{{.RW}}{{end}}{{end}}' "$(compose ps -q location-mcp)")" || return 1
	[[ "$writable" == "false" ]] || { info "samples mount writable: '$writable'"; return 1; }
}

# stack_call_tool <name> <arguments JSON>: a stateless 2026-07-28 tools/call over Streamable HTTP; prints the response.
stack_call_tool() {
	local meta='{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientInfo":{"name":"e2e","version":"0"},"io.modelcontextprotocol/clientCapabilities":{}}'
	curl --silent --max-time 120 "http://127.0.0.1:$MCP_PORT/mcp" \
		-H 'Accept: application/json, text/event-stream' -H 'Content-Type: application/json' \
		-H 'MCP-Protocol-Version: 2026-07-28' -H 'Mcp-Method: tools/call' -H "Mcp-Name: $1" \
		--data "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"_meta\":$meta,\"name\":\"$1\",\"arguments\":$2}}"
}

stack_converts_a_sample() {
	local reply
	reply="$(stack_call_tool convert_file '{"path":"samples/capitals.csv","to":"ecef"}')" || return 1
	grep -q '"isError":false' <<<"$reply" && grep -q '"total":40' <<<"$reply" \
		|| { info "convert_file reply: $reply"; return 1; }
}

stack_refuses_a_file_outside_the_samples() {
	local reply
	reply="$(stack_call_tool convert_file '{"path":"compose.yaml","to":"ecef"}')" || return 1
	grep -q '"isError":true' <<<"$reply" && grep -q 'outside the allowed directories' <<<"$reply" \
		|| { info "convert_file reply: $reply"; return 1; }
}

stack_database_marker_survives() {
	local found
	found="$(stack_psql --tuples-only --no-align --command "SELECT to_regclass('$STACK_MARKER_TABLE')" | tr -d '\r')" || return 1
	[[ "$found" == "$STACK_MARKER_TABLE" ]]
}

stack_exit_codes_are_zero() {
	local service code
	for service in location-service location-mcp; do
		code="$(docker inspect --format '{{.State.ExitCode}}' "$(compose ps -aq "$service")")" || return 1
		[[ "$code" == "0" ]] || { info "$service exited with $code"; return 1; }
	done
}

stack_deploy_package_is_clean() {
	local deploy="$REPO_ROOT/deploy" leaked
	[[ -f "$deploy/location-mcp" || -f "$deploy/location-mcp.exe" ]] || { info "no server binary in deploy/"; return 1; }
	[[ -f "$deploy/location-mcp.local.toml" ]] || { info "no server configuration in deploy/"; return 1; }
	[[ -f "$deploy/location-demo" || -f "$deploy/location-demo.exe" ]] || { info "no demo host binary in deploy/"; return 1; }
	[[ -f "$deploy/location-demo.local.toml" ]] || { info "no demo host configuration in deploy/"; return 1; }
	[[ -f "$deploy/VERSION" ]] || { info "no VERSION in deploy/"; return 1; }
	leaked="$(deploy_leaks "$deploy")"
	[[ -z "$leaked" ]] || { info "unexpected files: $leaked"; return 1; }
}

stack_project_is_gone() {
	local filter="label=com.docker.compose.project=$COMPOSE_PROJECT" left
	left="$(docker ps --all --quiet --filter "$filter"; docker network ls --quiet --filter "$filter"; docker volume ls --quiet --filter "$filter")"
	[[ -z "$left" ]] || { info "left over: $left"; return 1; }
}

# stack_map_view_reply_is_the_view <reply>: one content of the map view, with the MCP Apps MIME type.
stack_map_view_reply_is_the_view() {
	[[ "$(grep -o '"mimeType":"text/html;profile=mcp-app"' <<<"$1" | wc -l)" -eq 1 ]] \
		&& grep -q '"uri":"ui://location-mcp/map"' <<<"$1" \
		|| { info "resources/read reply: ${1:0:300}"; return 1; }
}

STACK_MAP_VIEW_REQUEST='{"jsonrpc":"2.0","id":1,"method":"resources/read","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientInfo":{"name":"e2e","version":"0"},"io.modelcontextprotocol/clientCapabilities":{}},"uri":"ui://location-mcp/map"}}'

stack_serves_the_map_view() {
	local reply
	reply="$(curl --silent --max-time 30 "http://127.0.0.1:$MCP_PORT/mcp" \
		-H 'Accept: application/json, text/event-stream' -H 'Content-Type: application/json' \
		-H 'MCP-Protocol-Version: 2026-07-28' -H 'Mcp-Method: resources/read' -H 'Mcp-Name: ui://location-mcp/map' \
		--data "$STACK_MAP_VIEW_REQUEST")" || return 1
	stack_map_view_reply_is_the_view "$reply"
}

stack_deploy_binary_serves_the_map_view() {
	local reply
	reply="$(cd "$REPO_ROOT/deploy" && printf '%s\n' "$STACK_MAP_VIEW_REQUEST" \
		| ./location-mcp --config location-mcp.local.toml serve --transport stdio 2>/dev/null)" || return 1
	stack_map_view_reply_is_the_view "$reply"
}

stack_deploy_binary_answers_on_stdio() {
	local request reply commit
	request='{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientInfo":{"name":"e2e","version":"0"},"io.modelcontextprotocol/clientCapabilities":{}}}}'
	commit="$(cut -d' ' -f1 "$REPO_ROOT/deploy/VERSION")"
	reply="$(cd "$REPO_ROOT/deploy" && printf '%s\n' "$request" \
		| ./location-mcp --config location-mcp.local.toml serve --transport stdio 2>/dev/null)" || return 1
	grep -q '"jsonrpc":"2.0"' <<<"$reply" && grep -q '"name":"location-mcp"' <<<"$reply" \
		&& grep -q "\"version\":\"$commit\"" <<<"$reply" \
		|| { info "stdio reply: $reply"; return 1; }
}

stack_e2e() {
	require_docker
	require_cmd curl "Install curl."
	require_cmd bun "Install Bun 1.x: https://bun.sh"
	require_cmd git "Install Git: https://git-scm.com"

	STACK_WAS_RUNNING="$(compose ps --status running --services)"
	local volume_existed=""
	docker volume inspect "${COMPOSE_PROJECT}_postgres-data" >/dev/null 2>&1 && volume_existed=1
	trap stack_restore EXIT

	info "Bringing the stack down"
	compose down >/dev/null

	info "Port pre-flight"
	stack_check "up.sh refuses a busy port $MCP_PORT before building" stack_preflight_rejects_busy_port

	info "Raising the stack"
	"$REPO_ROOT/scripts/up.sh"
	local expected
	expected="$(git -C "$REPO_ROOT" describe --always --dirty)"
	stack_check "both apps report $expected" stack_reports_version "$expected"
	stack_check "every published port is bound to 127.0.0.1" stack_ports_on_loopback_only
	stack_check "neither app container runs as root" stack_runs_as_non_root
	stack_check "the MCP container mounts samples/ read-only" stack_samples_are_read_only
	stack_check "the container serves the map view over Streamable HTTP" stack_serves_the_map_view
	stack_check "convert_file converts samples/capitals.csv in the container" stack_converts_a_sample
	stack_check "convert_file refuses a host file outside samples/" stack_refuses_a_file_outside_the_samples

	stack_psql --command "CREATE TABLE $STACK_MARKER_TABLE (id integer)" >/dev/null
	"$REPO_ROOT/scripts/up.sh"
	stack_check "a second up.sh keeps the database volume" stack_database_marker_survives
	stack_psql --command "DROP TABLE $STACK_MARKER_TABLE" >/dev/null

	info "Stopping the stack"
	compose stop >/dev/null
	stack_check "both app containers exited with status 0" stack_exit_codes_are_zero

	info "Deploy package"
	"$REPO_ROOT/scripts/build.sh"
	stack_check "deploy/ holds both binaries, their configurations and VERSION, and no sources or symbols" stack_deploy_package_is_clean
	stack_check "the packaged binary answers server/discover on stdio" stack_deploy_binary_answers_on_stdio
	stack_check "the packaged binary serves the map view on stdio" stack_deploy_binary_serves_the_map_view

	if [[ -n "$volume_existed" ]]; then
		info "Purge: skipped, the database volume existed before this run and stays"
	else
		info "Purge"
		"$REPO_ROOT/scripts/down.sh" --purge
		stack_check "down.sh --purge leaves no container, network or volume of the project" stack_project_is_gone
	fi

	if [[ "$STACK_FAILURES" -gt 0 ]]; then
		info "$STACK_FAILURES check(s) failed"
		return 1
	fi
}
