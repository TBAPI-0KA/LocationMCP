# Test module for the shell helpers in scripts/: sourced by scripts/test.sh.

register_suite scripts

# Runs every scripts/tests/*.test.sh, each a standalone Bash script that fails with a non-zero exit.
scripts_unit() {
	local failed=0 file
	for file in "$REPO_ROOT"/scripts/tests/*.test.sh; do
		info "scripts: ${file##*/}"
		bash "$file" || failed=1
	done
	return "$failed"
}
