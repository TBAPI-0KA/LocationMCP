//! The question for the origin of an ENU conversion, answered and declined.

use serde_json::json;

use crate::support::{Host, accept, assert_near, decline, form};

targets!(scenario: stdio_2026_07_28, stdio_2025_11_25, http_2026_07_28, http_2025_11_25);

async fn scenario(host: &Host) {
	let to_enu = json!({
		"from": "llh",
		"to": "enu",
		"point": { "latitude": 48.8606, "longitude": 2.3376 },
	});
	host.user.answer(accept(
		json!({ "latitude": 48.8584, "longitude": 2.2945, "height": 0 }),
	));
	let converted = host
		.call("convert_coordinates", &to_enu)
		.await
		.succeeded()
		.json();
	assert_near(&converted["point"]["east"], 3_162.496, 1e-3);
	assert_near(&converted["point"]["north"], 245.551, 1e-3);
	assert_near(&converted["point"]["up"], -0.787, 1e-3);
	let questions = host.user.questions();
	let [question] = questions.as_slice() else {
		panic!("one question, not {questions:?}");
	};
	let (message, mut fields) = form(question);
	assert!(message.contains("origin"), "{message}");
	fields.sort_unstable();
	assert_eq!(fields, ["height", "latitude", "longitude"]);

	host.user.answer(decline());
	let declined = host.call("convert_coordinates", &to_enu).await.failed();
	assert!(
		declined
			.own()
			.first()
			.is_some_and(|line| line.starts_with("Error: origin: ")),
		"{}",
		declined.text()
	);
	assert_eq!(host.user.questions().len(), 2);
}
