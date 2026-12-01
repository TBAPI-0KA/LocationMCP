//! Conversion between coordinate frames, and geodesic measurements.

use std::{borrow::Cow, collections::BTreeMap, sync::Arc};

use location_client::{
	conversions::{ConversionRequest, ConversionResult, SourcePoint, SourcePoints},
	coordinates::{EcefPoint, EnuPoint, Frame, LlhPoint},
	measurements::{
		AreaRequest, AreaResult, DestinationRequest, DestinationResult, DistanceMethod,
		DistanceRequest, DistanceResult,
	},
	service::LocationService,
};
use rmcp::handler::server::router::tool::ToolRouter;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{
	Deserialize,
	de::{
		DeserializeOwned,
		value::{Error as ValueError, MapDeserializer},
	},
};

use super::{
	Definition, Effect,
	errors::{Subject, ToolFailure},
	route,
};
use crate::LocationMcpServer;

/// The routes of `convert_coordinates`, `measure_distance`, `find_destination` and `measure_area`.
#[must_use]
pub fn router(service: &Arc<dyn LocationService>) -> ToolRouter<LocationMcpServer> {
	ToolRouter::new()
		.with_route(route(&CONVERT_COORDINATES, service, convert_coordinates))
		.with_route(route(&MEASURE_DISTANCE, service, measure_distance))
		.with_route(route(&FIND_DESTINATION, service, find_destination))
		.with_route(route(&MEASURE_AREA, service, measure_area))
}

const CONVERT_COORDINATES: Definition = Definition {
	name: "convert_coordinates",
	title: "Convert coordinates",
	description: "Converts one point between coordinate frames on the WGS 84 datum. Frames: `llh` \
		(geodetic latitude and longitude in degrees, height in meters above the ellipsoid, 0 when \
		omitted), `ecef` (Earth-centered, Earth-fixed x, y and z in meters) and `enu` (east, north \
		and up in meters in the local tangent plane of an origin). `point` has the members of the \
		frame `from`. `origin`, an LLH point, is required when `from` or `to` is `enu`. Returns the \
		point in the members of the frame `to`.",
	effect: Effect::Reads,
};

const MEASURE_DISTANCE: Definition = Definition {
	name: "measure_distance",
	title: "Measure distance",
	description: "Measures the distance in meters between two LLH points on the WGS 84 datum: \
		latitude and longitude in degrees, height in meters above the ellipsoid, 0 when omitted. \
		`method` is `geodesic` (the default: the shortest path on the ellipsoid), `haversine` (a \
		great circle on the mean sphere) or `chord` (the straight line between the points). Returns \
		the distance and, where the method defines them, the initial and final azimuths in degrees \
		clockwise from true north, in [0, 360).",
	effect: Effect::Reads,
};

const FIND_DESTINATION: Definition = Definition {
	name: "find_destination",
	title: "Find destination",
	description: "Finds the point reached from `origin`, an LLH point on the WGS 84 datum (latitude \
		and longitude in degrees, height in meters), by traveling `distance` meters along the \
		geodesic that starts at `azimuth`, in degrees clockwise from true north, in [0, 360). Returns \
		the point and the final azimuth of the geodesic there, in degrees clockwise from true north.",
	effect: Effect::Reads,
};

const MEASURE_AREA: Definition = Definition {
	name: "measure_area",
	title: "Measure area",
	description: "Measures the polygon on the WGS 84 ellipsoid whose edges are the geodesics between \
		consecutive `vertices`, closed from the last vertex back to the first. `vertices` are at least \
		three LLH points, latitude and longitude in degrees; heights are ignored. Returns the area in \
		square meters and the perimeter in meters.",
	effect: Effect::Reads,
};

/// An LLH point on the WGS 84 datum.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Llh {
	/// Geodetic latitude in degrees, in [-90, 90].
	#[schemars(range(min = -90, max = 90))]
	latitude: f64,
	/// Longitude in degrees, in [-180, 180].
	#[schemars(range(min = -180, max = 180))]
	longitude: f64,
	/// Meters above the ellipsoid, within ±1e9; 0 when omitted.
	#[serde(default)]
	#[schemars(range(min = -1e9, max = 1e9))]
	height: f64,
}

impl From<Llh> for LlhPoint {
	fn from(
		Llh {
			latitude,
			longitude,
			height,
		}: Llh,
	) -> Self {
		Self {
			latitude,
			longitude,
			height,
		}
	}
}

/// Earth-centered, Earth-fixed coordinates (EPSG:4978).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Ecef {
	/// Meters, within ±1e9.
	#[schemars(range(min = -1e9, max = 1e9))]
	x: f64,
	/// Meters, within ±1e9.
	#[schemars(range(min = -1e9, max = 1e9))]
	y: f64,
	/// Meters, within ±1e9.
	#[schemars(range(min = -1e9, max = 1e9))]
	z: f64,
}

impl From<Ecef> for EcefPoint {
	fn from(Ecef { x, y, z }: Ecef) -> Self {
		Self { x, y, z }
	}
}

/// East, North and Up in the local tangent plane of the origin.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Enu {
	/// Meters, within ±1e9.
	#[schemars(range(min = -1e9, max = 1e9))]
	east: f64,
	/// Meters, within ±1e9.
	#[schemars(range(min = -1e9, max = 1e9))]
	north: f64,
	/// Meters, within ±1e9.
	#[schemars(range(min = -1e9, max = 1e9))]
	up: f64,
}

impl From<Enu> for EnuPoint {
	fn from(Enu { east, north, up }: Enu) -> Self {
		Self { east, north, up }
	}
}

/// The `point` of a conversion, read as a map because its members follow `from`; the tool checks
/// them against that frame. Its schema offers the shape of each frame.
#[derive(Debug, Deserialize)]
#[serde(transparent)]
pub(super) struct PointMembers(BTreeMap<String, f64>);

impl JsonSchema for PointMembers {
	fn schema_name() -> Cow<'static, str> {
		"PointMembers".into()
	}

	// Inline, so that the `point` property itself is the `anyOf`.
	fn inline_schema() -> bool {
		true
	}

	fn json_schema(generator: &mut SchemaGenerator) -> Schema {
		json_schema!({
			"anyOf": [
				generator.subschema_for::<Llh>(),
				generator.subschema_for::<Ecef>(),
				generator.subschema_for::<Enu>(),
			]
		})
	}
}

/// The arguments of `convert_coordinates`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConvertCoordinatesArguments {
	/// The frame of `point`.
	from: Frame,
	/// The frame to convert `point` into.
	to: Frame,
	/// The point, in the members of `from`: `latitude`, `longitude` and optionally `height` for `llh`; `x`, `y` and `z` for `ecef`; `east`, `north` and `up` for `enu`.
	point: PointMembers,
	/// The origin of the local tangent plane, an LLH point; required when `from` or `to` is `enu`.
	origin: Option<Llh>,
}

/// The arguments of `measure_distance`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MeasureDistanceArguments {
	/// The first point.
	from: Llh,
	/// The second point.
	to: Llh,
	/// `geodesic` on the ellipsoid, the default; `haversine` on the mean sphere; `chord`, the straight line.
	#[serde(default)]
	method: DistanceMethod,
}

/// The arguments of `find_destination`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FindDestinationArguments {
	/// The start point.
	origin: Llh,
	/// Degrees clockwise from true north, in [0, 360).
	#[schemars(range(min = 0), extend("exclusiveMaximum" = 360))]
	azimuth: f64,
	/// Meters along the geodesic, in [0, 1e9].
	#[schemars(range(min = 0, max = 1e9))]
	distance: f64,
}

/// The arguments of `measure_area`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MeasureAreaArguments {
	/// At least three points; the polygon closes from the last back to the first.
	#[schemars(length(min = 3))]
	vertices: Vec<Llh>,
}

/// `convert_coordinates`: the point in the frame `to`.
///
/// # Errors
/// When `point` lacks the members of `from` or has others, when `origin` is missing although a
/// frame is ENU, or when the service fails.
pub async fn convert_coordinates(
	service: Arc<dyn LocationService>,
	arguments: ConvertCoordinatesArguments,
) -> Result<ConversionResult, ToolFailure> {
	let request = conversion_request(arguments)?;
	service
		.convert(&request)
		.await
		.map_err(|error| ToolFailure::service(&error, Subject::default()))
}

/// The request of a conversion, once `point` has the members of `from` and an ENU frame has its
/// origin.
fn conversion_request(
	arguments: ConvertCoordinatesArguments,
) -> Result<ConversionRequest, ToolFailure> {
	let ConvertCoordinatesArguments {
		from,
		to,
		point,
		origin,
	} = arguments;
	let point = match from {
		Frame::Llh => read_point::<Llh, _>(point).map(SourcePoint::Llh),
		Frame::Ecef => read_point::<Ecef, _>(point).map(SourcePoint::Ecef),
		Frame::Enu => read_point::<Enu, _>(point).map(SourcePoint::Enu),
	}
	.ok_or_else(|| ToolFailure::new(format!("point: a point in {}.", members_of(from))))?;
	let origin = checked_origin(Some(from), to, origin)?;
	Ok(ConversionRequest { point, to, origin })
}

/// `points` in the members of `from`, all of that frame; a failure names the first point that has
/// other members.
pub(super) fn source_points(
	from: Frame,
	points: Vec<PointMembers>,
) -> Result<SourcePoints, ToolFailure> {
	fn read_all<T: DeserializeOwned, P: From<T>>(
		points: Vec<PointMembers>,
	) -> Result<Vec<P>, usize> {
		points
			.into_iter()
			.enumerate()
			.map(|(index, members)| read_point::<T, P>(members).ok_or(index))
			.collect()
	}
	match from {
		Frame::Llh => read_all::<Llh, _>(points).map(SourcePoints::Llh),
		Frame::Ecef => read_all::<Ecef, _>(points).map(SourcePoints::Ecef),
		Frame::Enu => read_all::<Enu, _>(points).map(SourcePoints::Enu),
	}
	.map_err(|index| ToolFailure::new(format!("points[{index}]: a point in {}.", members_of(from))))
}

/// The origin of a conversion from `from`, when it is known, to `to`: required when either frame
/// is ENU.
pub(super) fn checked_origin(
	from: Option<Frame>,
	to: Frame,
	origin: Option<Llh>,
) -> Result<Option<LlhPoint>, ToolFailure> {
	if origin.is_none() && (from == Some(Frame::Enu) || to == Frame::Enu) {
		return Err(ToolFailure::new(
			"origin: required when `from` or `to` is `enu`, as the LLH point at the origin of the \
			 local tangent plane.",
		));
	}
	Ok(origin.map(LlhPoint::from))
}

/// `members` as a point of the frame `T`, when they are exactly that frame's members.
fn read_point<T: DeserializeOwned, P: From<T>>(members: PointMembers) -> Option<P> {
	T::deserialize(MapDeserializer::<_, ValueError>::new(members.0.into_iter()))
		.ok()
		.map(P::from)
}

/// The members a point of `frame` has, as a failure names them.
fn members_of(frame: Frame) -> &'static str {
	match frame {
		Frame::Llh => "`llh` has the members latitude, longitude and, optionally, height",
		Frame::Ecef => "`ecef` has the members x, y and z",
		Frame::Enu => "`enu` has the members east, north and up",
	}
}

/// `measure_distance`: the distance by the method, `geodesic` unless the arguments name another.
///
/// # Errors
/// When the service fails.
pub async fn measure_distance(
	service: Arc<dyn LocationService>,
	arguments: MeasureDistanceArguments,
) -> Result<DistanceResult, ToolFailure> {
	let request = DistanceRequest {
		from: arguments.from.into(),
		to: arguments.to.into(),
		method: arguments.method,
	};
	service
		.distance(&request)
		.await
		.map_err(|error| ToolFailure::service(&error, Subject::default()))
}

/// `find_destination`: the end of the geodesic, and its azimuth there.
///
/// # Errors
/// When the service fails.
pub async fn find_destination(
	service: Arc<dyn LocationService>,
	arguments: FindDestinationArguments,
) -> Result<DestinationResult, ToolFailure> {
	let request = DestinationRequest {
		origin: arguments.origin.into(),
		azimuth: arguments.azimuth,
		distance: arguments.distance,
	};
	service
		.destination(&request)
		.await
		.map_err(|error| ToolFailure::service(&error, Subject::default()))
}

/// `measure_area`: the area and perimeter of the polygon.
///
/// # Errors
/// When the service fails.
pub async fn measure_area(
	service: Arc<dyn LocationService>,
	arguments: MeasureAreaArguments,
) -> Result<AreaResult, ToolFailure> {
	let request = AreaRequest {
		vertices: arguments.vertices.into_iter().map(LlhPoint::from).collect(),
	};
	service
		.area(&request)
		.await
		.map_err(|error| ToolFailure::service(&error, Subject::default()))
}
