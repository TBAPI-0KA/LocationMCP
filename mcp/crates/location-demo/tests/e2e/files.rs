//! A file outside the allowed directories, refused by `convert_file` when the client declares no
//! roots.

use serde_json::json;

use crate::support::Host;

targets!(scenario: stdio_2026_07_28, stdio_2025_11_25, http_2026_07_28, http_2025_11_25);

async fn scenario(host: &Host) {
	let refused = host
		.call(
			"convert_file",
			&json!({ "path": "compose.yaml", "to": "ecef" }),
		)
		.await
		.failed();
	assert!(
		refused
			.own()
			.first()
			.is_some_and(|line| line.starts_with("Error: path: outside the allowed directories")),
		"{}",
		refused.text()
	);
}
