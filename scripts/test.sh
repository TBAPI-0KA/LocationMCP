#!/usr/bin/env bash
# Runs the static checks, unit tests, integration tests and end-to-end tests of the project.
#
#   scripts/test.sh [--static] [--unit] [--integration] [--e2e]
#
# Without flags every group runs. Workspaces plug in through scripts/lib/test-*.sh: a module
# calls `register_suite <name>` and defines any of <name>_static, <name>_unit,
# <name>_integration and <name>_e2e. Each function runs in its own subshell with errexit on, so a failing
# command fails the step, and the run continues with the next one. To add a group, append it
# to TEST_GROUPS; its flag is --<group> and its functions are <suite>_<group>.

set -uo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/lib/common.sh"

TEST_GROUPS=(static unit integration e2e)
TEST_SUITES=()
TEST_RESULTS=()

register_suite() {
	TEST_SUITES+=("$1")
}

usage() {
	local flags="" group
	for group in "${TEST_GROUPS[@]}"; do
		flags+=" [--$group]"
	done
	printf 'Usage: scripts/test.sh%s\n' "$flags" >&2
}

selected=()
for arg in "$@"; do
	matched=""
	for group in "${TEST_GROUPS[@]}"; do
		if [[ "$arg" == "--$group" ]]; then
			selected+=("$group")
			matched=1
		fi
	done
	[[ -n "$matched" ]] || { usage; exit 2; }
done
[[ ${#selected[@]} -gt 0 ]] || selected=("${TEST_GROUPS[@]}")

source "$REPO_ROOT/scripts/lib/database.sh"

trap 'exit 130' INT TERM

for module in "$REPO_ROOT"/scripts/lib/test-*.sh; do
	source "$module"
done

for group in "${TEST_GROUPS[@]}"; do
	[[ " ${selected[*]} " == *" $group "* ]] || continue
	for suite in "${TEST_SUITES[@]}"; do
		step="${suite}_${group}"
		declare -F "$step" >/dev/null || continue
		info ""
		info "==> $suite: $group"
		( set -e; "$step" )
		if [[ $? -eq 0 ]]; then
			TEST_RESULTS+=("PASS  $suite $group")
		else
			TEST_RESULTS+=("FAIL  $suite $group")
		fi
	done
done

info ""
info "Summary"
failed=0
for result in ${TEST_RESULTS[@]+"${TEST_RESULTS[@]}"}; do
	info "  $result"
	[[ "$result" == FAIL* ]] && failed=1
done
exit "$failed"
