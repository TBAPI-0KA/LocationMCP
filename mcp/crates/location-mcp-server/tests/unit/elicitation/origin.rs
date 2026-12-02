use location_client::coordinates::{Frame, LlhPoint};
use location_mcp_server::{elicitation::origin::resolve_origin, tools::Halt};
use rmcp::model::{ElicitResult, ElicitationAction};
use serde_json::json;

use super::{
	accepted, answering, canceled, declined, first_round, not_to_be_asked, without_elicitation,
};

const ORIGIN: LlhPoint = LlhPoint {
	latitude: 48.8584,
	longitude: 2.2945,
	height: 35.0,
};

/// The text of a failure naming `origin`.
fn failure(halt: Halt) -> String {
	let Halt::Failure(failure) = halt else {
		panic!("a failure: {halt:?}");
	};
	assert!(failure.text().starts_with("origin: "), "{failure:?}");
	failure.text().to_owned()
}

#[tokio::test]
async fn an_origin_in_the_call_or_a_conversion_without_enu_asks_nothing() {
	for (from, to, origin) in [
		(Some(Frame::Llh), Frame::Enu, Some(ORIGIN)),
		(Some(Frame::Enu), Frame::Llh, Some(ORIGIN)),
		(Some(Frame::Llh), Frame::Ecef, None),
		(None, Frame::Llh, None),
	] {
		let resolved = resolve_origin(&not_to_be_asked(), from, to, origin).await;
		assert_eq!(resolved.ok(), Some(origin), "{from:?} to {to:?}");
	}
}

#[tokio::test]
async fn an_accepted_origin_is_the_origin_with_height_zero_unless_given() {
	let resolved = resolve_origin(
		&answering(accepted(
			json!({ "latitude": 48.8584, "longitude": 2.2945, "height": 35 }),
		)),
		Some(Frame::Llh),
		Frame::Enu,
		None,
	)
	.await;
	assert_eq!(resolved.ok(), Some(Some(ORIGIN)));
	let resolved = resolve_origin(
		&answering(accepted(
			json!({ "latitude": -33.8568, "longitude": 151.2153 }),
		)),
		Some(Frame::Enu),
		Frame::Ecef,
		None,
	)
	.await;
	let expected = LlhPoint {
		latitude: -33.8568,
		longitude: 151.2153,
		height: 0.0,
	};
	assert_eq!(resolved.ok(), Some(Some(expected)));
}

#[tokio::test]
async fn an_answer_that_is_no_point_in_range_names_origin() {
	for content in [
		Some(json!({ "latitude": 120, "longitude": 0 })),
		Some(json!({ "latitude": 0, "longitude": -180.5 })),
		Some(json!({ "latitude": "north", "longitude": 0 })),
		Some(json!({ "longitude": 0 })),
		None,
	] {
		let answer = match content.clone() {
			Some(content) => accepted(content),
			None => ElicitResult::new(ElicitationAction::Accept),
		};
		let halt = resolve_origin(&answering(answer), Some(Frame::Llh), Frame::Enu, None)
			.await
			.expect_err("no origin");
		let text = failure(halt);
		assert!(text.contains("not an LLH point"), "{content:?}: {text}");
	}
}

#[tokio::test]
async fn a_declined_or_canceled_question_names_origin() {
	for answer in [declined(), canceled()] {
		let halt = resolve_origin(&answering(answer), None, Frame::Enu, None)
			.await
			.expect_err("no origin");
		let text = failure(halt);
		assert!(text.contains("asked"), "{text}");
	}
}

#[tokio::test]
async fn a_client_that_cannot_be_asked_gets_the_answer_of_old() {
	let halt = resolve_origin(&without_elicitation(), Some(Frame::Enu), Frame::Llh, None)
		.await
		.expect_err("no origin");
	assert_eq!(
		failure(halt),
		"origin: required when `from` or `to` is `enu`, as the LLH point at the origin of the \
		 local tangent plane."
	);
}

#[tokio::test]
async fn a_modern_client_is_asked_with_the_origin_form() {
	let halt = resolve_origin(&first_round(), Some(Frame::Llh), Frame::Enu, None)
		.await
		.expect_err("a question");
	let Halt::Question(result) = halt else {
		panic!("a question: {halt:?}");
	};
	let requests = result.input_requests.expect("input requests");
	assert_eq!(requests.keys().collect::<Vec<_>>(), ["origin"]);
}
