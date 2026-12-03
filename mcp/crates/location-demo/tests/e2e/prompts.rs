//! The prompts, one of them with a created place embedded, and the completion of their arguments.

use crate::support::Host;

targets!(scenario: stdio_2026_07_28, stdio_2025_11_25, http_2026_07_28, http_2025_11_25);

async fn scenario(host: &Host) {
	let prompts = host.run("prompts").await.succeeded();
	assert_eq!(
		prompts.own(),
		[
			"compare-places <from> <to>",
			"convert-file <path> <to>",
			"explore-place <place> [<radius>]",
		],
		"{}",
		prompts.text()
	);

	let place = host.create_place("prompts", 41.8902, 12.4922).await;
	let explored = host
		.run(&format!("prompt explore-place place={}", place.id))
		.await
		.succeeded();
	assert!(
		explored.contains(&format!("resource: {}", place.uri()))
			&& explored.contains(&place.name)
			&& explored.contains("find_nearby_places"),
		"{}",
		explored.text()
	);

	let frames = host.run("complete convert-file to e").await.succeeded();
	assert_eq!(frames.own(), ["ecef", "enu"], "{}", frames.text());

	let paths = host
		.run("complete convert-file path samples/cap")
		.await
		.succeeded();
	assert_eq!(
		paths.own(),
		["samples/capitals-ecef.csv", "samples/capitals.csv"],
		"{}",
		paths.text()
	);
}
