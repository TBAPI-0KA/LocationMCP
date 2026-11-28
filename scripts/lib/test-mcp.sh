# Test module for the Cargo workspace in mcp/: sourced by scripts/test.sh.

register_suite mcp

mcp_cargo() {
	require_cmd cargo "install Rust stable from https://rustup.rs"
	(cd "$REPO_ROOT/mcp" && cargo "$@")
}

mcp_static() {
	info "mcp: rustfmt"
	mcp_cargo fmt --all --check || return 1
	info "mcp: clippy"
	mcp_cargo clippy --workspace --all-targets --locked -- -D warnings
}

mcp_unit() {
	info "mcp: unit tests"
	mcp_cargo test --workspace --test unit --locked
}

mcp_integration() {
	info "mcp: integration tests"
	mcp_cargo test --workspace --test integration --locked
}
