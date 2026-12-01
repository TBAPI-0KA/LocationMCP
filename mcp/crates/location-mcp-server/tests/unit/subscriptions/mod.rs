mod hub;
mod relay;

use location_mcp_server::subscriptions::accepted_filter;
use rmcp::model::SubscriptionFilter;

const PLACE_URI: &str = "location://places/0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";
const JOB_URI: &str = "location://jobs/0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91";
const RESULT_URI: &str = "location://jobs/0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91/result";

#[test]
fn a_listen_filter_keeps_resource_list_changes_and_template_uris_only() {
	let requested = SubscriptionFilter::builder()
		.resources_list_changed()
		.tools_list_changed()
		.prompts_list_changed()
		.resource_subscriptions([PLACE_URI, "file:///etc/hosts", JOB_URI, RESULT_URI])
		.build();
	let accepted = accepted_filter(&requested);
	assert_eq!(accepted.resources_list_changed, Some(true));
	assert_eq!(accepted.tools_list_changed, None);
	assert_eq!(accepted.prompts_list_changed, None);
	assert_eq!(
		accepted.resource_subscriptions,
		Some(vec![
			PLACE_URI.to_owned(),
			JOB_URI.to_owned(),
			RESULT_URI.to_owned()
		])
	);
}

#[test]
fn a_filter_without_resources_accepts_none() {
	let requested = SubscriptionFilter::builder().tools_list_changed().build();
	assert_eq!(accepted_filter(&requested), SubscriptionFilter::new());
}
