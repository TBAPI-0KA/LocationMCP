//! Client roots: they widen `convert_file` for a legacy client that declared them, and for no
//! other client; path completion keeps to the configured roots.

use std::{
	fs,
	path::{Path, PathBuf},
	sync::Arc,
	time::Duration,
};

use location_client::{
	jobs::JobStatus,
	service::{LocationService, MockLocationService},
};
use location_mcp_server::{
	batch::{
		Batches,
		watcher::{MockJobWatcher, Outcome},
	},
	files::fs::FsFileAccess,
	subscriptions::{SubscriptionHub, hub::InMemorySubscriptionHub},
};
use rmcp::model::{
	ArgumentInfo, CallToolResult, ClientCapabilities, CompleteRequestParams, Reference,
};
use serde_json::json;
use tempfile::TempDir;
use url::Url;

use super::{Client, Recorder, connect};
use crate::{
	elicitation::job,
	support::{Era, call, error_text, link_directory, within},
};

const CSV: &str = "latitude,longitude\n48.8584,2.2945\n";

/// A temporary directory holding the configured root, a client's root and a directory outside
/// both, each with a coordinate file.
struct Tree {
	_directory: TempDir,
	base: PathBuf,
	configured: PathBuf,
	client: PathBuf,
	outside: PathBuf,
}

impl Tree {
	fn new() -> Self {
		// Below the build directory, as the file access tests keep theirs.
		let directory =
			tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("temporary directory");
		let base = dunce::canonicalize(directory.path()).expect("canonical temporary directory");
		let (configured, client, outside) = (
			base.join("configured"),
			base.join("client"),
			base.join("outside"),
		);
		for (directory, file) in [
			(&configured, "configured.csv"),
			(&client, "points.csv"),
			(&outside, "secret.csv"),
		] {
			fs::create_dir_all(directory).expect("a directory");
			fs::write(directory.join(file), CSV).expect("a file");
		}
		Self {
			_directory: directory,
			base,
			configured,
			client,
			outside,
		}
	}

	/// A handler whose files come from the configured root, and whose jobs complete at once.
	async fn connect(&self, era: Era, recorder: &Recorder) -> Client {
		let files =
			FsFileAccess::new(vec![self.configured.clone()], 1024, 10).expect("file access");
		let mut watcher = MockJobWatcher::new();
		watcher
			.expect_run()
			.returning(|request, _, _| Ok(Outcome::Completed(job(request, JobStatus::Completed))));
		let batches = Batches {
			files: Arc::new(files),
			watcher: Arc::new(watcher),
			poll_interval: Duration::from_secs(1),
		};
		// The service has no expectations: a completed job of more than 100 points is not read.
		let service: Arc<dyn LocationService> = Arc::new(MockLocationService::new());
		let hub: Arc<dyn SubscriptionHub> = Arc::new(InMemorySubscriptionHub::default());
		connect(&service, &hub, &batches, era, recorder.clone()).await
	}
}

fn uri(directory: &Path) -> String {
	Url::from_directory_path(directory)
		.expect("an absolute path")
		.to_string()
}

fn roots() -> ClientCapabilities {
	ClientCapabilities::builder()
		.enable_roots()
		.enable_roots_list_changed()
		.build()
}

async fn convert(client: &Client, file: &Path) -> CallToolResult {
	let path = file.to_str().expect("a UTF-8 path");
	call(
		client,
		"convert_file",
		json!({ "path": path, "to": "ecef" }),
	)
	.await
}

fn outside_text(roots: &[&Path]) -> String {
	let roots: Vec<String> = roots
		.iter()
		.map(|root| format!("`{}`", root.display()))
		.collect();
	format!(
		"path: outside the allowed directories: {}.",
		roots.join(", ")
	)
}

#[tokio::test]
async fn a_legacy_clients_root_widens_convert_file_and_is_asked_once() {
	let tree = Tree::new();
	let recorder = Recorder::new(Era::Legacy, roots());
	recorder.set_roots(&[uri(&tree.client)]);
	let client = tree.connect(Era::Legacy, &recorder).await;
	for file in [
		tree.client.join("points.csv"),
		tree.configured.join("configured.csv"),
	] {
		let result = convert(&client, &file).await;
		assert_eq!(result.is_error, Some(false), "{result:?}");
	}
	assert_eq!(recorder.roots_asked(), 1);
}

#[tokio::test]
async fn a_change_of_roots_makes_the_server_ask_again() {
	let tree = Tree::new();
	let recorder = Recorder::new(Era::Legacy, roots());
	recorder.set_roots(&[uri(&tree.client)]);
	let client = tree.connect(Era::Legacy, &recorder).await;
	let file = tree.client.join("points.csv");
	assert_eq!(convert(&client, &file).await.is_error, Some(false));

	recorder.set_roots(&[]);
	within(
		"announce the change",
		client.peer().notify_roots_list_changed(),
	)
	.await
	.expect("the notification is sent");
	let result = convert(&client, &file).await;
	assert_eq!(error_text(&result), outside_text(&[&tree.configured]));
	assert_eq!(recorder.roots_asked(), 2);
}

#[tokio::test]
async fn roots_of_other_schemes_and_missing_directories_are_ignored() {
	let tree = Tree::new();
	let recorder = Recorder::new(Era::Legacy, roots());
	recorder.set_roots(&[
		"https://example.com/coordinates".to_owned(),
		uri(&tree.base.join("missing")),
		uri(&tree.client),
	]);
	let client = tree.connect(Era::Legacy, &recorder).await;
	let result = convert(&client, &tree.client.join("points.csv")).await;
	assert_eq!(result.is_error, Some(false), "{result:?}");
	let result = convert(&client, &tree.outside.join("secret.csv")).await;
	assert_eq!(
		error_text(&result),
		outside_text(&[&tree.configured, &tree.client])
	);
}

#[tokio::test]
async fn a_link_out_of_a_client_root_is_refused() {
	let tree = Tree::new();
	let link = tree.client.join("escape");
	if let Err(error) = link_directory(&tree.outside, &link) {
		eprintln!("skipped: cannot link a directory here: {error}");
		return;
	}
	let recorder = Recorder::new(Era::Legacy, roots());
	recorder.set_roots(&[uri(&tree.client)]);
	let client = tree.connect(Era::Legacy, &recorder).await;
	let result = convert(&client, &link.join("secret.csv")).await;
	assert_eq!(
		error_text(&result),
		outside_text(&[&tree.configured, &tree.client])
	);
}

#[tokio::test]
async fn a_modern_clients_roots_are_never_asked_and_widen_nothing() {
	let tree = Tree::new();
	let recorder = Recorder::new(Era::Modern, roots());
	recorder.set_roots(&[uri(&tree.client)]);
	let client = tree.connect(Era::Modern, &recorder).await;
	let result = convert(&client, &tree.client.join("points.csv")).await;
	assert_eq!(error_text(&result), outside_text(&[&tree.configured]));
	assert_eq!(recorder.roots_asked(), 0);
}

#[tokio::test]
async fn the_path_completion_offers_the_configured_roots_only() {
	let tree = Tree::new();
	let recorder = Recorder::new(Era::Legacy, roots());
	recorder.set_roots(&[uri(&tree.client)]);
	let client = tree.connect(Era::Legacy, &recorder).await;
	let request = CompleteRequestParams::new(
		Reference::for_prompt("convert-file"),
		ArgumentInfo::new("path", ""),
	);
	let values = within("complete", client.complete(request))
		.await
		.expect("a completion")
		.completion
		.values;
	assert!(
		values.iter().any(|value| value.ends_with("configured.csv")),
		"{values:?}"
	);
	assert!(
		!values.iter().any(|value| value.ends_with("points.csv")),
		"{values:?}"
	);
	assert_eq!(recorder.roots_asked(), 0);
}
