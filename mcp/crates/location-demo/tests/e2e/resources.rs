//! A created place as a resource: listed, read, and its id completed; the templates.

use crate::support::Host;

targets!(scenario: stdio_2026_07_28, stdio_2025_11_25, http_2026_07_28, http_2025_11_25);

async fn scenario(host: &Host) {
	let place = host.create_place("resources", 51.5007, -0.1246).await;
	let uri = place.uri();

	let listed = host.run("resources").await.succeeded();
	assert!(
		listed
			.own()
			.iter()
			.any(|line| line.starts_with(&uri) && line.ends_with(&place.name)),
		"{uri} is not listed"
	);

	let read = host.run(&format!("read {uri}")).await.succeeded();
	assert!(
		read.contains(&format!(r#""id": "{}""#, place.id))
			&& read.contains(&format!(r#""name": "{}""#, place.name)),
		"{}",
		read.text()
	);

	let templates = host.run("templates").await.succeeded();
	assert_eq!(
		templates.own(),
		[
			"location://places/{id}",
			"location://jobs/{id}",
			"location://jobs/{id}/result",
		],
		"{}",
		templates.text()
	);

	// The first word of the name is unique to the place.
	let start = place.name.split_whitespace().next().expect("a name");
	let completed = host
		.run(&format!("complete location://places/{{id}} id {start}"))
		.await
		.succeeded();
	assert!(
		completed.own().contains(&place.id.as_str()),
		"{}",
		completed.text()
	);
}
