#!/usr/bin/env bash
# Stops the stack and removes its containers and network.
#
#   scripts/down.sh [--purge]
#
# --purge also removes the database volume.

set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/lib/common.sh"

args=()
for arg in "$@"; do
	case "$arg" in
		--purge) args+=(--volumes) ;;
		*) printf 'Usage: scripts/down.sh [--purge]\n' >&2; exit 2 ;;
	esac
done

require_docker
compose down ${args[@]+"${args[@]}"}
