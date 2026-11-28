#!/usr/bin/env bash
# Tests for scripts/lib/common.sh: require_docker and require_cmd.

set -uo pipefail

SCRIPTS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT
failures=0

fail() {
	printf 'FAIL: %s\n' "$1" >&2
	failures=$((failures + 1))
}

# run_helper <path-prefix> <command...>: runs a command with common.sh sourced; sets status and output.
run_helper() {
	local path_prefix="$1"
	shift
	output="$(PATH="$path_prefix:$PATH" bash -c 'source "$1/lib/common.sh"; shift; "$@"' _ "$SCRIPTS_DIR" "$@" 2>&1)"
	status=$?
}

# A docker whose daemon is unreachable: compose is installed, `info` fails.
mkdir "$WORK_DIR/daemon-down"
cat >"$WORK_DIR/daemon-down/docker" <<'FAKE'
#!/usr/bin/env bash
[[ "$1" == "info" ]] && exit 1
exit 0
FAKE
chmod +x "$WORK_DIR/daemon-down/docker"

run_helper "$WORK_DIR/daemon-down" require_docker
[[ $status -ne 0 ]] || fail "require_docker succeeded although 'docker info' fails"
[[ "$output" == *"Docker is not running"* ]] || fail "require_docker did not say Docker is not running: $output"

run_helper "$WORK_DIR" require_cmd location-mcp-no-such-tool "Install it."
[[ $status -ne 0 ]] || fail "require_cmd succeeded for a missing tool"
[[ "$output" == *"location-mcp-no-such-tool"* ]] || fail "require_cmd did not name the missing tool: $output"
[[ "$output" == *"Install it."* ]] || fail "require_cmd did not show the hint: $output"

run_helper "$WORK_DIR" require_cmd bash "unused"
[[ $status -eq 0 ]] || fail "require_cmd failed for an existing tool: $output"

exit $((failures > 0))
