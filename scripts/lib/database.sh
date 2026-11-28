# The Compose PostgreSQL that the integration tests use. Sourced by scripts/test.sh after
# common.sh; stops the database on exit when it started it.

TEST_STATE_DIR="$(mktemp -d)"
DATABASE_STARTED_MARKER="$TEST_STATE_DIR/database-started"

stop_test_database() {
	if [[ -e "$DATABASE_STARTED_MARKER" ]]; then
		info "Stopping the test database"
		compose stop postgres >/dev/null
	fi
	rm -rf "$TEST_STATE_DIR"
}
trap stop_test_database EXIT

# Makes the Compose PostgreSQL available and healthy. Starts it when it is not running and
# stops it again when the script exits; a database that was already running is left alone.
require_test_database() {
	require_docker
	# Captured first: grep -q exiting on its match would fail the pipeline with SIGPIPE under pipefail.
	local running
	running="$(compose ps --status running --services)"
	if grep -qx postgres <<<"$running"; then
		info "Using the running test database"
		# Only waits for it to be healthy; --no-recreate keeps a changed compose.yaml from replacing it.
		compose up --detach --wait --no-recreate postgres >/dev/null
	else
		info "Starting the test database"
		# The marker is a file because suites run in subshells.
		touch "$DATABASE_STARTED_MARKER"
		compose up --detach --wait postgres >/dev/null
	fi
}
