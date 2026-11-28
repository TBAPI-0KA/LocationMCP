//! One cancellation token for the whole process, fired by Ctrl-C or SIGTERM.

use tokio_util::sync::CancellationToken;

/// Returns a token that is cancelled on the first Ctrl-C or SIGTERM.
///
/// # Errors
/// When the signal handlers cannot be installed.
pub fn on_signal() -> anyhow::Result<CancellationToken> {
	let token = CancellationToken::new();
	let signal = wait_for_signal()?;
	let trigger = token.clone();
	tokio::spawn(async move {
		signal.await;
		tracing::info!("shutdown requested");
		trigger.cancel();
	});
	Ok(token)
}

/// SIGTERM needs an explicit handler: as PID 1 in a container the process has no default action for it.
#[cfg(unix)]
fn wait_for_signal() -> anyhow::Result<impl Future<Output = ()>> {
	use tokio::signal::unix::{SignalKind, signal};

	let mut terminate = signal(SignalKind::terminate())?;
	let mut interrupt = signal(SignalKind::interrupt())?;
	Ok(async move {
		tokio::select! {
			_ = terminate.recv() => {}
			_ = interrupt.recv() => {}
		}
	})
}

#[cfg(not(unix))]
#[expect(
	clippy::unnecessary_wraps,
	reason = "same signature as the Unix variant"
)]
fn wait_for_signal() -> anyhow::Result<impl Future<Output = ()>> {
	Ok(async {
		let _ = tokio::signal::ctrl_c().await;
	})
}
