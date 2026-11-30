//! The location service's REST API, one method per endpoint the MCP server uses.

use async_trait::async_trait;

use crate::{
	conversions::{BatchConversionRequest, ConversionRequest, ConversionResult},
	error::ServiceError,
	jobs::{Job, JobResult},
	measurements::{
		AreaRequest, AreaResult, DestinationRequest, DestinationResult, DistanceRequest,
		DistanceResult,
	},
	places::{NearbyPlaceList, NearbyQuery, Place, PlaceCreate, PlaceList, PlacePatch},
};

/// The location service. Ids are passed as given: the service validates them, so a malformed id
/// comes back as a validation problem. `.` and `..`, which cannot be one path segment, come back
/// as a 404 problem without a request.
///
/// Every method fails with a [`ServiceError`]: the service's problem for a request it rejects,
/// or a transport failure.
#[cfg_attr(feature = "mocks", mockall::automock)]
#[async_trait]
pub trait LocationService: Send + Sync {
	/// `POST /api/v1/conversions`.
	///
	/// # Errors
	/// See [`ServiceError`].
	async fn convert(&self, request: &ConversionRequest) -> Result<ConversionResult, ServiceError>;

	/// `POST /api/v1/geodesy/distance`.
	///
	/// # Errors
	/// See [`ServiceError`].
	async fn distance(&self, request: &DistanceRequest) -> Result<DistanceResult, ServiceError>;

	/// `POST /api/v1/geodesy/destination`.
	///
	/// # Errors
	/// See [`ServiceError`].
	async fn destination(
		&self,
		request: &DestinationRequest,
	) -> Result<DestinationResult, ServiceError>;

	/// `POST /api/v1/geodesy/area`.
	///
	/// # Errors
	/// See [`ServiceError`].
	async fn area(&self, request: &AreaRequest) -> Result<AreaResult, ServiceError>;

	/// `GET /api/v1/places`: at most `limit` places, after the page that returned `cursor`.
	///
	/// # Errors
	/// See [`ServiceError`].
	async fn list_places(
		&self,
		limit: u32,
		cursor: Option<String>,
	) -> Result<PlaceList, ServiceError>;

	/// `GET /api/v1/places/{id}`.
	///
	/// # Errors
	/// See [`ServiceError`]; a 404 problem when no place has the id.
	async fn get_place(&self, id: &str) -> Result<Place, ServiceError>;

	/// `POST /api/v1/places`.
	///
	/// # Errors
	/// See [`ServiceError`]; a 409 problem when the name is taken.
	async fn create_place(&self, place: &PlaceCreate) -> Result<Place, ServiceError>;

	/// `PATCH /api/v1/places/{id}`.
	///
	/// # Errors
	/// See [`ServiceError`]; a 404 problem when no place has the id, a 409 problem when the new
	/// name is taken.
	async fn update_place(&self, id: &str, patch: &PlacePatch) -> Result<Place, ServiceError>;

	/// `DELETE /api/v1/places/{id}`.
	///
	/// # Errors
	/// See [`ServiceError`]; a 404 problem when no place has the id.
	async fn delete_place(&self, id: &str) -> Result<(), ServiceError>;

	/// `GET /api/v1/places/nearby`.
	///
	/// # Errors
	/// See [`ServiceError`].
	async fn nearby_places(&self, query: &NearbyQuery) -> Result<NearbyPlaceList, ServiceError>;

	/// `POST /api/v1/conversions/batch`: the job, queued.
	///
	/// # Errors
	/// See [`ServiceError`].
	async fn submit_batch(&self, request: &BatchConversionRequest) -> Result<Job, ServiceError>;

	/// `GET /api/v1/jobs/{id}`.
	///
	/// # Errors
	/// See [`ServiceError`]; a 404 problem when no job has the id.
	async fn get_job(&self, id: &str) -> Result<Job, ServiceError>;

	/// `GET /api/v1/jobs/{id}/result`.
	///
	/// # Errors
	/// See [`ServiceError`]; a 409 `job-not-completed` problem, with the job's status, before the
	/// job completes.
	async fn job_result(&self, id: &str) -> Result<JobResult, ServiceError>;

	/// `DELETE /api/v1/jobs/{id}`: the job, cancelled; a job cancelled before is answered as it is.
	///
	/// # Errors
	/// See [`ServiceError`]; a 409 `job-finished` problem, with the job's status, when the job
	/// completed or failed.
	async fn cancel_job(&self, id: &str) -> Result<Job, ServiceError>;
}
