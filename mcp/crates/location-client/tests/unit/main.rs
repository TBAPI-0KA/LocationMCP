mod conversions;
mod coordinates;
mod error;
mod feed;
mod jobs;
mod measurements;
mod places;

/// The JSON Schema 2020-12 of what serializing a `T` writes, as a tool's output schema describes it.
fn output_schema<T: schemars::JsonSchema>() -> serde_json::Value {
	let schema = schemars::generate::SchemaSettings::draft2020_12()
		.for_serialize()
		.into_generator()
		.into_root_schema_for::<T>();
	serde_json::to_value(schema).unwrap()
}
