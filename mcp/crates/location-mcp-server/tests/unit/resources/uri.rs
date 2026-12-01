use location_mcp_server::resources::uri::{MalformedUri, ResourceUri};

const ID: &str = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";

#[test]
fn the_three_templates_parse_and_build_the_same_uri() {
	let cases = [
		(
			format!("location://places/{ID}"),
			ResourceUri::Place(ID.to_owned()),
		),
		(
			format!("location://jobs/{ID}"),
			ResourceUri::Job(ID.to_owned()),
		),
		(
			format!("location://jobs/{ID}/result"),
			ResourceUri::JobResult(ID.to_owned()),
		),
	];
	for (text, expected) in cases {
		let parsed: ResourceUri = text.parse().expect("a resource URI");
		assert_eq!(parsed, expected, "{text}");
		assert_eq!(parsed.id(), ID);
		assert_eq!(parsed.to_string(), text);
	}
}

#[test]
fn anything_else_is_malformed() {
	let upper = ID.to_uppercase();
	let cases = [
		String::new(),
		"location://nowhere/1".to_owned(),
		"location://places/{id}".to_owned(),
		format!("file://places/{ID}"),
		format!("location:/places/{ID}"),
		format!("location://places/{upper}"),
		format!("location://places/{ID}/"),
		format!("location://places/{ID}/result"),
		format!("location://places/{ID}?view=full"),
		format!("location://jobs/{ID}/points"),
		format!("location://jobs/{ID}/result/"),
		format!("location://jobs/{ID}#result"),
		"location://places/0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a9".to_owned(),
		"location://places/0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a9g".to_owned(),
		"location://places/0197f3a26c1e-7b52-9d4a-3f8e2b1c7a90a".to_owned(),
		"location://places".to_owned(),
		"location://jobs/".to_owned(),
	];
	for text in cases {
		assert_eq!(text.parse::<ResourceUri>(), Err(MalformedUri), "{text}");
	}
}
