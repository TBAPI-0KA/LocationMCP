//! What 2026-07-28 deprecates, offered on 2025-11-25: a log message, sampling, and over stdio the
//! roots, which 2026-07-28 does not declare.

// rmcp marks sampling deprecated; `describe_place` is built on it.
#![allow(deprecated)]

use std::fs;

use rmcp::model::SamplingMessageContentBlock;
use serde_json::json;

use crate::support::{Host, Target, repository};

targets!(scenario: stdio_2025_11_25, http_2025_11_25, stdio_2026_07_28);

async fn scenario(host: &Host) {
	if host.target.legacy() {
		logging(host).await;
		sampling(host).await;
	}
	if host.target.stdio() {
		roots(host.target).await;
	}
}

async fn logging(host: &Host) {
	host.run("level info").await.succeeded();
	let mark = host.terminal.mark();
	host.create_place("legacy logging", 48.8606, 2.3376).await;
	host.terminal
		.expect_line(mark, "the log message of the created place", |line| {
			line == r#"log info location-mcp: "A place was created.""#
		})
		.await;
}

async fn sampling(host: &Host) {
	let place = host.create_place("legacy sampling", 51.5007, -0.1246).await;
	let reply = format!("{}, described through sampling.", place.name);
	host.user.reply(&reply);
	let described = host
		.call("describe_place", &json!({ "id": place.id }))
		.await
		.succeeded()
		.json();
	assert_eq!(described["description"], reply.as_str());
	let requests = host.user.sampling_requests();
	let [request] = requests.as_slice() else {
		panic!("one sampling request, not {requests:?}");
	};
	assert_eq!(request.max_tokens, 200);
	let asked = request.messages.iter().any(|message| {
		message.content.iter().any(|block| {
			matches!(block, SamplingMessageContentBlock::Text(text) if text.text.contains(&place.id))
		})
	});
	assert!(asked, "the place is not in {request:?}");
}

/// A copy of `samples/capitals.csv` in a temporary directory, which a 2025-11-25 client declares as
/// its root, converts; a 2026-07-28 client declares no roots, and the same call is refused.
async fn roots(target: Target) {
	let directory = tempfile::tempdir().expect("a temporary directory");
	let root = dunce::canonicalize(directory.path()).expect("the temporary directory");
	let file = root.join("capitals.csv");
	fs::copy(repository().join("samples/capitals.csv"), &file).expect("a copy of the sample");
	let host = Host::connect(target, &[root]).await;
	let arguments = json!({ "path": file, "to": "ecef" });
	let converted = host.call("convert_file", &arguments).await;
	host.close().await;
	if target.legacy() {
		let converted = converted.succeeded();
		assert!(
			converted.contains("Converted 40 points from `llh` to `ecef`"),
			"{}",
			converted.text()
		);
	} else {
		let refused = converted.failed();
		assert!(
			refused.contains("Error: path: outside the allowed directories"),
			"{}",
			refused.text()
		);
	}
}
