//! Conversions between LLH, ECEF and ENU: one point at a time, or a batch as a job.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::coordinates::{EcefPoint, EnuPoint, Frame, LlhPoint};

/// The point to convert with its frame, sent as `from` and `point`, so the two cannot disagree.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "from", content = "point", rename_all = "lowercase")]
pub enum SourcePoint {
	Llh(LlhPoint),
	Ecef(EcefPoint),
	Enu(EnuPoint),
}

/// Points of one frame with that frame, sent as `from` and `points`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "from", content = "points", rename_all = "lowercase")]
pub enum SourcePoints {
	Llh(Vec<LlhPoint>),
	Ecef(Vec<EcefPoint>),
	Enu(Vec<EnuPoint>),
}

impl SourcePoints {
	/// The frame of the points.
	#[must_use]
	pub fn frame(&self) -> Frame {
		match self {
			Self::Llh(_) => Frame::Llh,
			Self::Ecef(_) => Frame::Ecef,
			Self::Enu(_) => Frame::Enu,
		}
	}

	/// How many points there are.
	#[must_use]
	pub fn len(&self) -> usize {
		match self {
			Self::Llh(points) => points.len(),
			Self::Ecef(points) => points.len(),
			Self::Enu(points) => points.len(),
		}
	}

	#[must_use]
	pub fn is_empty(&self) -> bool {
		self.len() == 0
	}
}

/// `POST /api/v1/conversions`: one point into the frame `to`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConversionRequest {
	#[serde(flatten)]
	pub point: SourcePoint,
	pub to: Frame,
	/// Origin of the local tangent plane. The service requires it when either frame is ENU.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub origin: Option<LlhPoint>,
}

/// `POST /api/v1/conversions/batch`: points of one frame into the frame `to`, as a job.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BatchConversionRequest {
	#[serde(flatten)]
	pub points: SourcePoints,
	pub to: Frame,
	/// Origin of the local tangent plane. The service requires it when either frame is ENU.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub origin: Option<LlhPoint>,
}

/// A converted point in the members of its frame; the reply names no frame, the members tell.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum ConvertedPoint {
	Llh(LlhPoint),
	Ecef(EcefPoint),
	Enu(EnuPoint),
}

/// The reply to a single conversion.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ConversionResult {
	pub point: ConvertedPoint,
}
