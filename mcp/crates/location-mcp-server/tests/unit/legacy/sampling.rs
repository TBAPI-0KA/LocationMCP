//! `describe_place` against a mocked sampler and service.

use std::{
	future::{pending, ready},
	sync::Arc,
};

use location_client::{
	error::ServiceError,
	places::{Place, PlacePatch},
	problems::{ErrorLocation, ProblemDetails, VALIDATION_ERROR, ValidationErrorItem},
	service::MockLocationService,
};
use location_mcp_server::{
	elicitation::questioner::Unanswered,
	legacy::sampling::{
		CANCELLED, DescribePlaceArguments, MAX_TOKENS, MockSampler, NO_TEXT, REFUSED,
		SYSTEM_PROMPT, describe_place,
	},
	tools::errors::ToolFailure,
};
use rmcp::model::{
	CreateMessageResult, ImageContent, Role, SamplingMessage, SamplingMessageContentBlock,
};
use serde_json::json;
use tokio_util::sync::CancellationToken;

const ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";
const SENTENCE: &str = "The Eiffel Tower is a wrought-iron lattice tower on the Champ de Mars in \
	Paris.";

fn place(description: Option<&str>) -> Place {
	Place {
		id: ID.to_owned(),
		name: "Eiffel Tower".to_owned(),
		description: description.map(str::to_owned),
		latitude: 48.8584,
		longitude: 2.2945,
		height: 0.0,
		tags: vec!["landmark".to_owned()],
		created_at: "2026-03-14T09:26:53.589Z".to_owned(),
		updated_at: "2026-03-14T09:26:53.589Z".to_owned(),
	}
}

fn arguments() -> DescribePlaceArguments {
	serde_json::from_value(json!({ "id": ID })).expect("arguments the schema accepts")
}

/// A service that holds the place, and must change nothing: it has no other expectations.
fn holding() -> MockLocationService {
	let mut service = MockLocationService::new();
	service
		.expect_get_place()
		.withf(|id| id == ID)
		.returning(|_| Ok(place(None)));
	service
}

/// A sampler whose model answers `content` once.
fn answering(content: SamplingMessageContentBlock) -> MockSampler {
	let mut sampler = MockSampler::new();
	sampler.expect_sample().times(1).return_once(move |_| {
		let message = SamplingMessage::new(Role::Assistant, content);
		Box::pin(ready(Ok(CreateMessageResult::new(
			message,
			"test-model".to_owned(),
		))))
	});
	sampler
}

async fn describe(
	service: MockLocationService,
	sampler: MockSampler,
) -> Result<Place, ToolFailure> {
	describe_place(
		Arc::new(service),
		Arc::new(sampler),
		CancellationToken::new(),
		arguments(),
	)
	.await
}

#[tokio::test]
async fn the_models_sentence_becomes_the_description() {
	let mut service = holding();
	service
		.expect_update_place()
		.withf(|id, patch| {
			*patch
				== PlacePatch {
					description: Some(Some(SENTENCE.to_owned())),
					..PlacePatch::default()
				}
				&& id == ID
		})
		.times(1)
		.returning(|_, _| Ok(place(Some(SENTENCE))));
	let mut sampler = MockSampler::new();
	sampler
		.expect_sample()
		.withf(|request| {
			let place = serde_json::to_string(&place(None)).unwrap();
			request.system_prompt.as_deref() == Some(SYSTEM_PROMPT)
				&& request.max_tokens == MAX_TOKENS
				&& request.messages == [SamplingMessage::user_text(place)]
		})
		.times(1)
		.return_once(|_| {
			let answer = SamplingMessage::assistant_text(format!("  {SENTENCE}\n"));
			Box::pin(ready(Ok(CreateMessageResult::new(
				answer,
				"test-model".to_owned(),
			))))
		});
	let described = describe(service, sampler).await;
	assert_eq!(described, Ok(place(Some(SENTENCE))));
}

#[tokio::test]
async fn a_refusal_stores_nothing() {
	let mut sampler = MockSampler::new();
	sampler
		.expect_sample()
		.times(1)
		.return_once(|_| Box::pin(ready(Err(Unanswered))));
	let failure = describe(holding(), sampler).await.unwrap_err();
	assert_eq!(failure.text(), REFUSED);
}

#[tokio::test]
async fn an_answer_without_text_stores_nothing() {
	for content in [
		SamplingMessageContentBlock::text(" \n "),
		SamplingMessageContentBlock::Image(ImageContent::new("iVBORw0KGgo=", "image/png")),
	] {
		let failure = describe(holding(), answering(content)).await.unwrap_err();
		assert_eq!(failure.text(), NO_TEXT);
	}
}

#[tokio::test]
async fn a_text_the_service_rejects_is_its_validation_problem() {
	let mut service = holding();
	service.expect_update_place().returning(|_, _| {
		Err(ServiceError::Problem(ProblemDetails {
			problem_type: VALIDATION_ERROR.to_owned(),
			title: "Invalid request".to_owned(),
			status: 400,
			detail: None,
			errors: vec![ValidationErrorItem {
				detail: "must be at most 1000 characters".to_owned(),
				location: ErrorLocation::Pointer("#/description".to_owned()),
			}],
			job_status: None,
		}))
	});
	let sampler = answering(SamplingMessageContentBlock::text(SENTENCE));
	let failure = describe(service, sampler).await.unwrap_err();
	assert_eq!(
		failure.text(),
		"description: must be at most 1000 characters"
	);
}

#[tokio::test]
async fn an_unknown_place_is_named_and_the_model_is_not_asked() {
	let mut service = MockLocationService::new();
	service.expect_get_place().returning(|_| {
		Err(ServiceError::Problem(ProblemDetails {
			problem_type: "about:blank".to_owned(),
			title: "Not Found".to_owned(),
			status: 404,
			detail: None,
			errors: Vec::new(),
			job_status: None,
		}))
	});
	// The sampler has no expectations: asking the model would fail the test.
	let failure = describe(service, MockSampler::new()).await.unwrap_err();
	assert_eq!(failure.text(), format!("No place with id `{ID}`."));
}

#[tokio::test]
async fn a_call_cancelled_while_the_model_is_asked_stores_nothing() {
	let mut sampler = MockSampler::new();
	sampler
		.expect_sample()
		.times(1)
		.return_once(|_| Box::pin(pending()));
	let cancelled = CancellationToken::new();
	cancelled.cancel();
	let failure = describe_place(
		Arc::new(holding()),
		Arc::new(sampler),
		cancelled,
		arguments(),
	)
	.await
	.unwrap_err();
	assert_eq!(failure.text(), CANCELLED);
}
