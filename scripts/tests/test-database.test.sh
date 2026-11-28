#!/usr/bin/env bash
# Tests for scripts/lib/database.sh: require_test_database starts the database only when it is
# down, and stops it at exit only when it started it.

set -uo pipefail

SCRIPTS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT
failures=0

fail() {
	printf 'FAIL: %s\n' "$1" >&2
	failures=$((failures + 1))
}

# A docker that answers `info` and `compose version`, lists FAKE_RUNNING as the running
# services, and appends every call to FAKE_LOG.
mkdir "$WORK_DIR/bin"
cat >"$WORK_DIR/bin/docker" <<'FAKE'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$FAKE_LOG"
case "$*" in
	*" ps "*) printf '%s' "$FAKE_RUNNING" ;;
esac
exit 0
FAKE
chmod +x "$WORK_DIR/bin/docker"

# run_scenario <running-services>: calls require_test_database and lets the script exit.
run_scenario() {
	FAKE_LOG="$WORK_DIR/calls.log"
	: >"$FAKE_LOG"
	FAKE_RUNNING="$1" FAKE_LOG="$FAKE_LOG" PATH="$WORK_DIR/bin:$PATH" bash -c '
		set -uo pipefail
		source "$1/lib/common.sh"
		source "$1/lib/database.sh"
		require_test_database
	' _ "$SCRIPTS_DIR" >/dev/null 2>&1
	status=$?
}

called() {
	grep -q "compose .* $1" "$FAKE_LOG"
}

run_scenario ""
[[ $status -eq 0 ]] || fail "require_test_database failed with the database down"
called "up --detach --wait postgres" || fail "database down: 'up' was not invoked"
called "stop postgres" || fail "database down: the database was not stopped at exit"

run_scenario "postgres"
[[ $status -eq 0 ]] || fail "require_test_database failed with the database running"
called "up --detach --wait --no-recreate postgres" || fail "database running: the health wait did not use --no-recreate"
called "up --detach --wait postgres" && fail "database running: 'up' could recreate the running container"
called "stop postgres" && fail "database running: 'stop' was invoked"

run_scenario "$(printf 'other\npostgres\n')"
called "stop postgres" && fail "database running among other services: 'stop' was invoked"

exit $((failures > 0))
