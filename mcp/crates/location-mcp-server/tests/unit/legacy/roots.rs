//! Client roots: `file://` URIs as local paths, and the answer kept per session until it changes.

use std::{
	future::{pending, ready},
	path::PathBuf,
	sync::{
		Arc,
		atomic::{AtomicUsize, Ordering},
	},
	time::Duration,
};

use location_mcp_server::{
	elicitation::questioner::Unanswered,
	legacy::roots::{MockClientRoots, ROOTS_TIMEOUT, SessionRoots, local_path},
};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

#[cfg(unix)]
#[test]
fn a_file_uri_is_its_path_percent_decoded() {
	assert_eq!(
		local_path("file:///srv/coordinate%20files"),
		Some(PathBuf::from("/srv/coordinate files"))
	);
	assert_eq!(
		local_path("file://localhost/srv/data"),
		Some(PathBuf::from("/srv/data"))
	);
}

#[cfg(windows)]
#[test]
fn a_file_uri_is_its_path_percent_decoded_with_its_drive_letter() {
	assert_eq!(
		local_path("file:///C:/coordinate%20files/samples"),
		Some(PathBuf::from(r"C:\coordinate files\samples"))
	);
	assert_eq!(
		local_path("file:///D:/data"),
		Some(PathBuf::from(r"D:\data"))
	);
}

#[test]
fn a_uri_of_another_scheme_or_none_names_no_path() {
	for uri in [
		"https://example.com/samples",
		"ftp://example.com/samples",
		"samples",
		"",
	] {
		assert_eq!(local_path(uri), None, "{uri}");
	}
}

/// The URI of a root that exists on no test machine.
#[cfg(unix)]
const ROOT: &str = "file:///srv/coordinate%20files";
#[cfg(windows)]
const ROOT: &str = "file:///C:/coordinate%20files";

/// The cancellation of a call that is not cancelled.
fn call() -> CancellationToken {
	CancellationToken::new()
}

/// A client that answers `roots/list` with `uris`, and how often it was asked.
fn answering(uris: &'static [&'static str]) -> (MockClientRoots, Arc<AtomicUsize>) {
	let asked = Arc::new(AtomicUsize::new(0));
	let counted = Arc::clone(&asked);
	let mut client = MockClientRoots::new();
	client.expect_list().returning(move || {
		counted.fetch_add(1, Ordering::SeqCst);
		Box::pin(ready(Ok(uris.iter().map(ToString::to_string).collect())))
	});
	(client, asked)
}

#[tokio::test]
async fn the_roots_are_asked_once_and_kept() {
	let (client, asked) = answering(&[ROOT, "https://example.com/samples"]);
	let roots = SessionRoots::default();
	let expected = Some(vec![local_path(ROOT).unwrap()]);
	assert_eq!(roots.get(&client, &call()).await, expected);
	assert_eq!(roots.get(&client, &call()).await, expected);
	assert_eq!(asked.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_change_makes_the_next_use_ask_again() {
	let (client, asked) = answering(&[ROOT]);
	let roots = SessionRoots::default();
	roots.get(&client, &call()).await;
	roots.forget();
	roots.get(&client, &call()).await;
	roots.get(&client, &call()).await;
	assert_eq!(asked.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_client_that_fails_to_answer_has_no_roots_and_is_asked_again() {
	let asked = Arc::new(AtomicUsize::new(0));
	let counted = Arc::clone(&asked);
	let mut client = MockClientRoots::new();
	client.expect_list().returning(move || {
		counted.fetch_add(1, Ordering::SeqCst);
		Box::pin(ready(Err(Unanswered)))
	});
	let roots = SessionRoots::default();
	assert_eq!(roots.get(&client, &call()).await, Some(Vec::new()));
	assert_eq!(roots.get(&client, &call()).await, Some(Vec::new()));
	assert_eq!(asked.load(Ordering::SeqCst), 2);
}

#[tokio::test(start_paused = true)]
async fn a_client_that_never_answers_has_no_roots_after_the_timeout() {
	let mut client = MockClientRoots::new();
	client
		.expect_list()
		.times(1)
		.returning(|| Box::pin(pending()));
	let started = Instant::now();
	assert_eq!(
		SessionRoots::default().get(&client, &call()).await,
		Some(Vec::new())
	);
	assert_eq!(started.elapsed(), ROOTS_TIMEOUT);
}

#[tokio::test(start_paused = true)]
async fn a_cancelled_call_stops_waiting_for_the_roots_at_once() {
	let mut client = MockClientRoots::new();
	client
		.expect_list()
		.times(1)
		.returning(|| Box::pin(pending()));
	let roots = SessionRoots::default();
	let cancelled = call();
	let started = Instant::now();
	let (answer, ()) = tokio::join!(roots.get(&client, &cancelled), async {
		tokio::task::yield_now().await;
		cancelled.cancel();
	});
	assert_eq!(answer, None);
	assert_eq!(started.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn a_call_does_not_wait_for_a_request_another_call_has_in_flight() {
	// The first request is never answered, the second is.
	let asked = Arc::new(AtomicUsize::new(0));
	let counted = Arc::clone(&asked);
	let mut client = MockClientRoots::new();
	client.expect_list().times(2).returning(move || {
		if counted.fetch_add(1, Ordering::SeqCst) == 0 {
			Box::pin(pending())
		} else {
			Box::pin(ready(Ok(vec![ROOT.to_owned()])))
		}
	});
	let roots = SessionRoots::default();
	let (waiting, other) = (call(), call());
	let started = Instant::now();
	let (first, second) = tokio::join!(roots.get(&client, &waiting), async {
		tokio::task::yield_now().await;
		let answer = roots.get(&client, &other).await;
		assert_eq!(
			started.elapsed(),
			Duration::ZERO,
			"no wait for the first request"
		);
		waiting.cancel();
		answer
	});
	assert_eq!(first, None);
	assert_eq!(second, Some(vec![local_path(ROOT).unwrap()]));
	assert_eq!(asked.load(Ordering::SeqCst), 2);
}
