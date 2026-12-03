//! End-to-end tests: the demo host's client against the stack's MCP container over Streamable HTTP
//! and the packaged server over stdio, each in 2026-07-28 and 2025-11-25. They need the stack up and
//! `deploy/` built, as `scripts/test.sh --e2e` leaves them before it runs this target.

/// One test per target, named after it, such as `batches::stdio_2025_11_25`.
/// `targets!(scenario: ...)` runs `scenario(&Host)` on a host connected to each target, which
/// deletes the places it created; `targets!(scenario(Target): ...)` runs `scenario(target)` alone.
macro_rules! targets {
	($scenario:ident: $($target:ident),+ $(,)?) => {
		$(
			#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
			async fn $target() {
				crate::support::run(crate::support::Target::$target(), $scenario).await;
			}
		)+
	};
	($scenario:ident(Target): $($target:ident),+ $(,)?) => {
		$(
			#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
			async fn $target() {
				$scenario(crate::support::Target::$target()).await;
			}
		)+
	};
}

mod support;

mod batches;
mod binary;
mod cancellation;
mod changes;
mod connection;
mod files;
mod legacy;
mod map_view;
mod places;
mod prompts;
mod questions;
mod resources;
mod tools;
