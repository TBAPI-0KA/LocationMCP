//! The roots a legacy client declares: `convert_file` also reads the files inside them.

use std::{
	path::PathBuf,
	sync::{
		Mutex, MutexGuard, PoisonError,
		atomic::{AtomicU64, Ordering},
	},
	time::Duration,
};

use futures::future::BoxFuture;
use rmcp::{Peer, RoleServer, service::RequestContext};
use tokio_util::sync::CancellationToken;
use url::Url;

use super::SessionState;
use crate::elicitation::questioner::Unanswered;

/// How long a client has to answer `roots/list`. Without an answer the call goes on with the
/// configured roots alone, and the next call asks again.
pub const ROOTS_TIMEOUT: Duration = Duration::from_secs(10);

/// Asks the client for its roots, on revisions before 2026-07-28: a `roots/list` request.
///
/// The method returns an owned future rather than being `async`, so that a test double can stand
/// for a client that never answers.
#[cfg_attr(feature = "mocks", mockall::automock)]
pub trait ClientRoots: Send + Sync {
	/// Sends `roots/list`; the future ends with the URIs of the client's roots, or with
	/// [`Unanswered`] when the client answers with an error or the connection closes.
	fn list(&self) -> BoxFuture<'static, Result<Vec<String>, Unanswered>>;
}

/// The session's peer, which rmcp lets send requests to clients of earlier revisions only.
impl ClientRoots for Peer<RoleServer> {
	fn list(&self) -> BoxFuture<'static, Result<Vec<String>, Unanswered>> {
		let peer = self.clone();
		Box::pin(async move {
			let result = peer.list_roots().await.map_err(|_| Unanswered)?;
			Ok(result.roots.into_iter().map(|root| root.uri).collect())
		})
	}
}

/// The local path a `file://` root names, percent-decoded, with its drive letter on Windows;
/// `None` for a URI of another scheme, or one that names no local path.
#[must_use]
pub fn local_path(uri: &str) -> Option<PathBuf> {
	let url = Url::parse(uri).ok()?;
	if url.scheme() != "file" {
		return None;
	}
	url.to_file_path().ok()
}

/// The roots of a session's client: asked on first use, and kept until the client says they
/// changed.
#[derive(Debug, Default)]
pub struct SessionRoots {
	/// The local paths as last answered, with the generation they were asked in.
	known: Mutex<Option<(u64, Vec<PathBuf>)>>,
	/// Moves on with each `notifications/roots/list_changed`.
	generation: AtomicU64,
}

impl SessionRoots {
	/// The local paths of the client's `file://` roots, as `client` answers `roots/list`; other
	/// URIs are left out. The client is asked on the first use and after each change, and calls in
	/// between take the answer kept. Nothing is locked while the client answers, so concurrent
	/// calls each ask rather than queue behind a client that is slow to answer. A client that does
	/// not answer within [`ROOTS_TIMEOUT`] has no roots for the call; `None` when `cancelled`, the
	/// call's cancellation, fires first.
	pub async fn get(
		&self,
		client: &dyn ClientRoots,
		cancelled: &CancellationToken,
	) -> Option<Vec<PathBuf>> {
		let generation = self.generation.load(Ordering::Acquire);
		if let Some((asked, roots)) = self.known().as_ref()
			&& *asked == generation
		{
			return Some(roots.clone());
		}
		let answer = tokio::select! {
			answer = tokio::time::timeout(ROOTS_TIMEOUT, client.list()) => answer,
			() = cancelled.cancelled() => return None,
		};
		let Ok(Ok(uris)) = answer else {
			return Some(Vec::new());
		};
		let roots: Vec<PathBuf> = uris.iter().filter_map(|uri| local_path(uri)).collect();
		// Kept with the generation it was asked in, so that a change announced meanwhile makes the
		// next call ask again; an answer to an earlier question never replaces a later one.
		let mut known = self.known();
		if known.as_ref().is_none_or(|(asked, _)| *asked <= generation) {
			*known = Some((generation, roots.clone()));
		}
		Some(roots)
	}

	fn known(&self) -> MutexGuard<'_, Option<(u64, Vec<PathBuf>)>> {
		self.known.lock().unwrap_or_else(PoisonError::into_inner)
	}

	/// `notifications/roots/list_changed`: the next use asks again.
	pub fn forget(&self) {
		self.generation.fetch_add(1, Ordering::AcqRel);
	}
}

/// The client roots of a tool call: those of a legacy session whose client declared `roots`,
/// asked through the call's peer; none for any other call. `None` when the call is cancelled while
/// its client is asked.
pub async fn client_roots(context: &RequestContext<RoleServer>) -> Option<Vec<PathBuf>> {
	let Some(session) = SessionState::of(context) else {
		return Some(Vec::new());
	};
	let declared = context
		.client_capabilities()
		.is_some_and(|capabilities| capabilities.roots.is_some());
	if !declared {
		return Some(Vec::new());
	}
	session.roots.get(&context.peer, &context.ct).await
}
