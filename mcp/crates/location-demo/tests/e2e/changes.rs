//! Change notifications: the resource list after a place is created, and the followed place after
//! it is updated.

use location_demo::{render::RESOURCE_LIST_CHANGED, session::Outcome};
use serde_json::json;

use crate::support::Host;

targets!(scenario: stdio_2026_07_28, stdio_2025_11_25, http_2026_07_28, http_2025_11_25);

async fn scenario(host: &Host) {
	// On 2025-11-25 the server sends the list changes from the handshake on.
	if !host.target.legacy() {
		assert_eq!(
			host.session.subscriptions().listen().await,
			Outcome::Succeeded
		);
	}
	// Other tests change the list too, so the change is not told apart from theirs.
	let mut created = None;
	host.until_printed(
		async || created = Some(host.create_place("changes", 41.8902, 12.4922).await),
		|line| line == RESOURCE_LIST_CHANGED,
	)
	.await;
	let place = created.expect("a created place");

	let uri = place.uri();
	let subscribed = host.run(&format!("subscribe {uri}")).await.succeeded();
	assert!(
		subscribed.contains(&format!("Subscribed to {uri}.")),
		"{}",
		subscribed.text()
	);
	let mut updates = 0;
	let changed = format!("changed: {uri}");
	host.until_printed(
		async || {
			updates += 1;
			let description = format!("{} update {updates}", place.name);
			host.call(
				"update_place",
				&json!({ "id": place.id, "description": description }),
			)
			.await
			.succeeded();
		},
		|line| line == changed,
	)
	.await;
}
