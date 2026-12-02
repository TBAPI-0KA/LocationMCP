use std::future::{pending, ready};

use location_mcp_server::elicitation::{
	Flow, forms,
	questioner::{Asked, MockClientAsker, Questioner, Unanswered},
};
use rmcp::model::{
	ClientCapabilities, ElicitRequestParams, ElicitResult, ElicitationCapability,
	FormElicitationCapability, InputRequest, ProtocolVersion, UrlElicitationCapability,
};
use serde_json::{Value, json};

use super::{
	TOOL, accepted, answering, arguments, call, canceled, declined, first_round, form_elicitation,
	questioner, states, without_elicitation,
};

fn origin() -> Value {
	json!({ "latitude": 48.8584, "longitude": 2.2945 })
}

/// The `requestState` and the request of an `input_required` result asking `flow`.
fn asked(asked: Asked, flow: Flow) -> (String, ElicitRequestParams) {
	let Asked::InputRequired(result) = asked else {
		panic!("an input_required result: {asked:?}");
	};
	let mut requests = result.input_requests.expect("input requests");
	assert_eq!(requests.len(), 1, "{requests:?}");
	let Some(InputRequest::Elicitation(request)) = requests.remove(flow.key()) else {
		panic!("an elicitation under `{}`: {requests:?}", flow.key());
	};
	let state = result.request_state.expect("a request state");
	assert_ne!(state, "");
	(state, request.params)
}

/// The questioner of a 2026-07-28 retry that echoes `state` and carries `responses`.
fn retry(state: Option<String>, responses: &[(&str, ElicitResult)]) -> Questioner {
	let mut call = call(
		ProtocolVersion::V_2026_07_28,
		form_elicitation(),
		MockClientAsker::new(),
	);
	call.request_state = state;
	call.input_responses = responses
		.iter()
		.map(|(key, response)| {
			let response = serde_json::to_value(response).expect("a response");
			((*key).to_owned(), response)
		})
		.collect();
	questioner(call)
}

#[tokio::test]
async fn a_modern_client_is_asked_with_an_input_required_result_and_a_sealed_state() {
	let (state, request) = asked(first_round().ask(forms::origin()).await, Flow::Origin);
	assert_eq!(
		states().open(&state, Flow::Origin, TOOL, &arguments()),
		Ok(())
	);
	let ElicitRequestParams::FormElicitationParams {
		message,
		requested_schema,
		..
	} = request
	else {
		panic!("a form: {request:?}");
	};
	assert_eq!(message, forms::origin().message);
	assert_eq!(requested_schema, forms::origin().schema);
}

#[tokio::test]
async fn a_modern_retry_with_its_state_brings_the_answer() {
	let state = states().seal(Flow::Origin, TOOL, &arguments());
	let answer = |response: ElicitResult| {
		let state = state.clone();
		async move {
			retry(Some(state), &[("origin", response)])
				.ask(forms::origin())
				.await
		}
	};
	let accepted_origin = answer(accepted(origin())).await;
	assert!(
		matches!(&accepted_origin, Asked::Accepted(Some(content)) if *content == origin()),
		"{accepted_origin:?}"
	);
	let declined = answer(declined()).await;
	assert!(matches!(declined, Asked::Declined), "{declined:?}");
	let canceled = answer(canceled()).await;
	assert!(matches!(canceled, Asked::Canceled), "{canceled:?}");
}

#[tokio::test]
async fn a_modern_retry_whose_state_does_not_open_is_asked_again_with_a_fresh_state() {
	let state = states().seal(Flow::Origin, TOOL, &arguments());
	let mut tampered = state.into_bytes();
	let middle = tampered.len() / 2;
	tampered[middle] = if tampered[middle] == b'A' { b'B' } else { b'A' };
	let tampered = String::from_utf8(tampered).expect("text");
	let of_deletion = states().seal(Flow::Deletion, TOOL, &arguments());
	for state in [Some(tampered), Some(of_deletion), None] {
		// An answer that would be used if the state opened.
		let asked = retry(state.clone(), &[("origin", accepted(origin()))])
			.ask(forms::origin())
			.await;
		let (fresh, _) = asked_again(asked, state.as_deref());
		assert_ne!(Some(fresh.as_str()), state.as_deref());
	}
}

#[tokio::test]
async fn a_modern_retry_without_an_answer_to_the_question_is_asked_again() {
	let state = states().seal(Flow::Origin, TOOL, &arguments());
	for responses in [
		vec![],
		vec![("confirm", accepted(json!({ "confirm": true })))],
	] {
		let asked = retry(Some(state.clone()), &responses)
			.ask(forms::origin())
			.await;
		asked_again(asked, Some(&state));
	}
}

/// The state and the request of a question asked again, after a retry with `state`.
fn asked_again(asked: Asked, state: Option<&str>) -> (String, ElicitRequestParams) {
	assert!(
		matches!(asked, Asked::InputRequired(_)),
		"{state:?}: {asked:?}"
	);
	self::asked(asked, Flow::Origin)
}

#[tokio::test]
async fn a_legacy_client_is_asked_during_the_call_and_its_answer_is_the_outcome() {
	let accepted_origin = answering(accepted(origin())).ask(forms::origin()).await;
	assert!(
		matches!(&accepted_origin, Asked::Accepted(Some(content)) if *content == origin()),
		"{accepted_origin:?}"
	);
	let declined = answering(declined()).ask(forms::origin()).await;
	assert!(matches!(declined, Asked::Declined), "{declined:?}");
	let canceled = answering(canceled()).ask(forms::origin()).await;
	assert!(matches!(canceled, Asked::Canceled), "{canceled:?}");
}

#[tokio::test]
async fn a_legacy_request_carries_the_form() {
	let mut client = MockClientAsker::new();
	client
		.expect_ask()
		.withf(|request| {
			*request
				== ElicitRequestParams::FormElicitationParams {
					meta: None,
					message: forms::origin().message,
					requested_schema: forms::origin().schema,
				}
		})
		.times(1)
		.return_once(|_| Box::pin(ready(Ok(declined()))));
	let questioner = questioner(call(
		ProtocolVersion::V_2025_11_25,
		form_elicitation(),
		client,
	));
	questioner.ask(forms::origin()).await;
}

#[tokio::test]
async fn a_legacy_request_that_fails_counts_as_canceled() {
	let mut client = MockClientAsker::new();
	client
		.expect_ask()
		.times(1)
		.return_once(|_| Box::pin(ready(Err(Unanswered))));
	let questioner = questioner(call(
		ProtocolVersion::V_2025_11_25,
		form_elicitation(),
		client,
	));
	let asked = questioner.ask(forms::origin()).await;
	assert!(matches!(asked, Asked::Canceled), "{asked:?}");
}

#[tokio::test]
async fn a_canceled_legacy_call_stops_waiting_for_the_answer() {
	let mut client = MockClientAsker::new();
	client
		.expect_ask()
		.times(1)
		.return_once(|_| Box::pin(pending()));
	let call = call(ProtocolVersion::V_2025_11_25, form_elicitation(), client);
	let cancelled = call.cancelled.clone();
	let questioner = questioner(call);
	let asking = tokio::spawn(async move { questioner.ask(forms::origin()).await });
	cancelled.cancel();
	let asked = asking.await.expect("the question ends");
	assert!(matches!(asked, Asked::Canceled), "{asked:?}");
}

#[tokio::test]
async fn a_client_without_form_elicitation_is_not_asked_in_either_era() {
	let url_only = ClientCapabilities::builder()
		.enable_elicitation_with(
			ElicitationCapability::new().with_url(UrlElicitationCapability::new()),
		)
		.build();
	for version in [ProtocolVersion::V_2025_11_25, ProtocolVersion::V_2026_07_28] {
		for capabilities in [
			None,
			Some(ClientCapabilities::default()),
			Some(url_only.clone()),
		] {
			// The asker expects no request.
			let mut call = call(
				version.clone(),
				ClientCapabilities::default(),
				MockClientAsker::new(),
			);
			call.capabilities = capabilities;
			let asked = questioner(call).ask(forms::origin()).await;
			assert!(matches!(asked, Asked::Unsupported), "{version}: {asked:?}");
		}
	}
	let asked = without_elicitation().ask(forms::origin()).await;
	assert!(matches!(asked, Asked::Unsupported), "{asked:?}");
}

#[tokio::test]
async fn a_client_that_declares_form_and_url_elicitation_is_asked() {
	let both = ClientCapabilities::builder()
		.enable_elicitation_with(
			ElicitationCapability::new()
				.with_form(FormElicitationCapability::new())
				.with_url(UrlElicitationCapability::new()),
		)
		.build();
	let questioner = questioner(call(
		ProtocolVersion::V_2026_07_28,
		both,
		MockClientAsker::new(),
	));
	asked(questioner.ask(forms::origin()).await, Flow::Origin);
}
