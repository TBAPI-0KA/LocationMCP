# Version stamping, sourced by up.sh and build.sh.

# compute_version [repository-dir]: prints the VERSION line, the commit from
# `git describe --always --dirty` (of this repository unless a directory is given), a space and
# the UTC build time in ISO 8601.
compute_version() {
	require_cmd git "Install Git: https://git-scm.com"
	local commit
	commit="$(git -C "${1:-$REPO_ROOT}" describe --always --dirty)" \
		|| die "cannot determine the commit with 'git describe'."
	printf '%s %s\n' "$commit" "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
}
