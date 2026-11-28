# Test module for the Bun workspace in service/. Sourced by scripts/test.sh.

register_suite service

SERVICE_DIR="$REPO_ROOT/service"

service_prepare() {
	require_cmd bun "Install Bun 1.x: https://bun.sh"
	cd "$SERVICE_DIR"
	bun install --frozen-lockfile
}

service_static() {
	service_prepare
	local failed=0
	bun run check:format || failed=1
	bun run check:lint || failed=1
	bun run check:types || failed=1
	return "$failed"
}

service_unit() {
	service_prepare
	bun run test:unit
}

service_integration() {
	require_test_database
	service_prepare
	bun run test:integration
}
