//! `GeoJSON` files of points (RFC 7946): `Point` and `MultiPoint` geometries, as LLH points.

use ::geojson::{GeoJson, Geometry, GeometryValue, Position};
use location_client::{conversions::SourcePoints, coordinates::LlhPoint};

use super::{FileError, FilePoints, PointLocation};

/// Parses a `GeoJSON` file of `Point` and `MultiPoint` geometries. Positions are
/// `[longitude, latitude]` with an optional height; features are numbered from 0 in document order,
/// and so are the points of a `MultiPoint`, which locate its positions.
///
/// # Errors
///
/// `FileError::Invalid` when the text is not `GeoJSON`, a feature has no geometry or another type of
/// geometry, or a position does not have two or three numbers.
pub fn parse(text: &str) -> Result<FilePoints, FileError> {
	let document = serde_json::from_str::<GeoJson>(text).map_err(|error| {
		// A position that is too short fails inside the geojson crate, without a line.
		match error.line() {
			0 => FileError::Invalid("the file is not valid GeoJSON.".to_owned()),
			line => FileError::Invalid(format!("the file is not valid GeoJSON (line {line}).")),
		}
	})?;
	let geometries: Vec<Option<Geometry>> = match document {
		GeoJson::Geometry(geometry) => vec![Some(geometry)],
		GeoJson::Feature(feature) => vec![feature.geometry],
		GeoJson::FeatureCollection(collection) => collection
			.features
			.into_iter()
			.map(|feature| feature.geometry)
			.collect(),
	};
	let mut points = Vec::new();
	let mut locations = Vec::new();
	for (index, geometry) in geometries.iter().enumerate() {
		let feature = PointLocation::Feature(index);
		let Some(geometry) = geometry else {
			return Err(FileError::Invalid(format!("{feature} has no geometry.")));
		};
		match &geometry.value {
			GeometryValue::Point { coordinates } => {
				points.push(point(feature, coordinates)?);
				locations.push(feature);
			}
			GeometryValue::MultiPoint { coordinates } => {
				for (number, position) in coordinates.iter().enumerate() {
					let location = PointLocation::MultiPoint {
						feature: index,
						point: number,
					};
					points.push(point(location, position)?);
					locations.push(location);
				}
			}
			other => {
				return Err(FileError::Invalid(format!(
					"{feature} is a `{}`; only `Point` and `MultiPoint` geometries are converted.",
					other.type_name()
				)));
			}
		}
	}
	Ok(FilePoints {
		points: SourcePoints::Llh(points),
		locations,
	})
}

fn point(location: PointLocation, position: &Position) -> Result<LlhPoint, FileError> {
	match *position.as_slice() {
		[longitude, latitude] => Ok(LlhPoint {
			latitude,
			longitude,
			height: 0.0,
		}),
		[longitude, latitude, height] => Ok(LlhPoint {
			latitude,
			longitude,
			height,
		}),
		_ => Err(FileError::Invalid(format!(
			"{location}: a position has 2 or 3 numbers, longitude, latitude and an optional height."
		))),
	}
}
