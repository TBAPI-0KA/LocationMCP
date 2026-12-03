# Test module for the Cargo workspace in mcp/: sourced by scripts/test.sh.

register_suite mcp

# The location service instance the integration tests run against, on the location_test database.
MCP_TEST_SERVICE_PORT=43263
# Relative to service/apps/location-service, where the instance runs.
MCP_TEST_SERVICE_CONFIG="../../../config/location-service.mcp-test.toml"
# Seconds the instance gets to report ready.
MCP_TEST_SERVICE_DEADLINE=30
MCP_TEST_SERVICE_PID=""

mcp_cargo() {
	require_cmd cargo "install Rust stable from https://rustup.rs"
	(cd "$REPO_ROOT/mcp" && cargo "$@")
}

mcp_static() {
	build_map_view
	info "mcp: rustfmt"
	mcp_cargo fmt --all --check || return 1
	info "mcp: clippy"
	mcp_cargo clippy --workspace --all-targets --locked -- -D warnings || return 1
	# --all-targets leaves out test targets with `test = false`, such as the end-to-end tests.
	mcp_cargo clippy -p location-demo --test e2e --locked -- -D warnings
}

mcp_unit() {
	build_map_view
	info "mcp: unit tests"
	mcp_cargo test --workspace --test unit --locked
}

# Starts the instance natively from the Bun workspace and waits until it reports ready; it is
# stopped when the calling step exits, whatever the outcome. Fails with the instance's output
# when it exits early or is not ready within the deadline.
mcp_start_test_service() {
	require_cmd curl "Install curl."
	local port="$MCP_TEST_SERVICE_PORT"
	if port_is_excluded "$port"; then
		die "port $port is inside a port range reserved by Windows (see 'netsh interface ipv4 show excludedportrange protocol=tcp'); the MCP integration tests need it for their location service."
	fi
	if port_is_listening "$port"; then
		die "port $port is already in use on 127.0.0.1; the MCP integration tests need it for their location service."
	fi
	local output="$TEST_STATE_DIR/mcp-test-service.log"
	info "Starting the location service for the MCP integration tests on 127.0.0.1:$port"
	# The entry point itself rather than the package script, so that one process runs it.
	(cd "$SERVICE_DIR/apps/location-service" && exec bun src/main.ts --config "$MCP_TEST_SERVICE_CONFIG") >"$output" 2>&1 &
	MCP_TEST_SERVICE_PID=$!
	trap mcp_stop_test_service EXIT
	local deadline=$((SECONDS + MCP_TEST_SERVICE_DEADLINE))
	until curl --silent --fail --max-time 2 "http://127.0.0.1:$port/health/ready" >/dev/null 2>&1; do
		if ! kill -0 "$MCP_TEST_SERVICE_PID" 2>/dev/null; then
			cat "$output" >&2
			die "the location service for the MCP integration tests exited before it was ready."
		fi
		if ((SECONDS >= deadline)); then
			cat "$output" >&2
			die "the location service for the MCP integration tests was not ready on port $port within ${MCP_TEST_SERVICE_DEADLINE}s."
		fi
		sleep 0.5
	done
}

# Stops the instance. On Windows, `bun` can be a launcher shim that runs the real executable as
# its child, which a signal to the shim would leave running: the whole process tree goes.
mcp_stop_test_service() {
	[[ -n "$MCP_TEST_SERVICE_PID" ]] || return 0
	info "Stopping the location service for the MCP integration tests"
	if is_windows; then
		taskkill //F //T //PID "$(cat "/proc/$MCP_TEST_SERVICE_PID/winpid" 2>/dev/null)" >/dev/null 2>&1 || true
	else
		kill "$MCP_TEST_SERVICE_PID" 2>/dev/null || true
	fi
	wait "$MCP_TEST_SERVICE_PID" 2>/dev/null || true
	MCP_TEST_SERVICE_PID=""
}

mcp_integration() {
	require_test_database
	service_prepare
	build_map_view
	mcp_start_test_service
	info "mcp: integration tests"
	mcp_cargo test --workspace --test integration --locked
}
