use std::time::Duration;

use location_demo::cancellation::Cancellation;

/// Whether `future` is ready within a moment.
async fn ready(future: impl Future<Output = ()>) -> bool {
	tokio::time::timeout(Duration::from_millis(10), future)
		.await
		.is_ok()
}

#[tokio::test(start_paused = true)]
async fn the_first_trigger_cancels_and_the_second_stops() {
	let cancellation = Cancellation::new();
	assert!(!cancellation.is_cancelled());
	assert!(!ready(cancellation.cancelled()).await);
	cancellation.trigger();
	assert!(cancellation.is_cancelled());
	assert!(ready(cancellation.cancelled()).await);
	assert!(!ready(cancellation.stopped()).await);
	cancellation.clone().trigger();
	assert!(ready(cancellation.stopped()).await);
}

#[tokio::test]
async fn a_command_that_ends_is_awaited_without_a_trigger() {
	let cancellation = Cancellation::new();
	assert_eq!(cancellation.on_ctrl_c(async { 7 }).await, 7);
	assert!(!cancellation.is_cancelled());
}
