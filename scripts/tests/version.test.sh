#!/usr/bin/env bash
# Tests for scripts/lib/version.sh: the VERSION line of a clean and of a modified tree.

set -uo pipefail

SCRIPTS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT
failures=0

fail() {
	printf 'FAIL: %s\n' "$1" >&2
	failures=$((failures + 1))
}

source "$SCRIPTS_DIR/lib/common.sh"
source "$SCRIPTS_DIR/lib/version.sh"

git init --quiet "$WORK_DIR/repo"
git -C "$WORK_DIR/repo" config core.autocrlf false
printf 'one\n' >"$WORK_DIR/repo/file.txt"
git -C "$WORK_DIR/repo" add file.txt
git -C "$WORK_DIR/repo" -c user.name=test -c user.email=test@example.com -c commit.gpgsign=false commit --quiet --message initial
sha="$(git -C "$WORK_DIR/repo" rev-parse --short HEAD)"

clean="$(compute_version "$WORK_DIR/repo")"
[[ "$clean" =~ ^([0-9a-f]+)\ [0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$ ]] \
	|| fail "clean tree: '$clean' is not '<short sha> <UTC ISO-8601 timestamp>'"
[[ "${clean%% *}" == "$sha" ]] || fail "clean tree: commit part '${clean%% *}' is not '$sha'"

printf 'two\n' >"$WORK_DIR/repo/file.txt"
dirty="$(compute_version "$WORK_DIR/repo")"
[[ "${dirty%% *}" == "$sha-dirty" ]] || fail "modified tree: commit part '${dirty%% *}' is not '$sha-dirty'"

exit $((failures > 0))
