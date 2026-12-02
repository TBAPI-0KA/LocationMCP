//! The service over HTTP with reqwest: the REST API and the event stream. Plain HTTP only, since
//! the service listens on loopback or on the Compose network.

use std::time::Duration;

use async_trait::async_trait;
use futures::{StreamExt, TryStreamExt};
use reqwest::{Client, ClientBuilder, RequestBuilder, Url, header};
use serde::{Serialize, de::DeserializeOwned};

use crate::{
	conversions::{BatchConversionRequest, ConversionRequest, ConversionResult},
	error::{ServiceError, read_reply},
	feed::{ByteStream, EventConnector},
	jobs::{Job, JobResult},
	measurements::{
		AreaRequest, AreaResult, DestinationRequest, DestinationResult, DistanceRequest,
		DistanceResult,
	},
	places::{NearbyPlaceList, NearbyQuery, Place, PlaceCreate, PlaceList, PlacePatch},
	service::LocationService,
};

/// How long opening a connection to the service may take.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);

/// Where the service answers, and how long a request may take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpClientConfig {
	/// The service's root, such as `http://127.0.0.1:43260`; the API paths are appended to it.
	pub base_url: Url,
	/// Bound on a whole request, from sending it to reading the reply.
	pub request_timeout: Duration,
}

/// Why an HTTP client could not be built.
#[derive(Debug, thiserror::Error)]
pub enum HttpClientError {
	#[error("the location service URL cannot carry a path")]
	UnsupportedUrl,
	#[error("cannot build the HTTP client")]
	Build(#[source] reqwest::Error),
}

/// [`LocationService`] over HTTP. Building it opens no connection.
#[derive(Debug, Clone)]
pub struct HttpLocationService {
	client: Client,
	root: ServiceRoot,
}

impl HttpLocationService {
	/// # Errors
	/// When the base URL cannot carry a path, or the HTTP client cannot be built.
	pub fn new(config: &HttpClientConfig) -> Result<Self, HttpClientError> {
		Ok(Self {
			client: build_client(client_builder().timeout(config.request_timeout))?,
			root: ServiceRoot::new(&config.base_url)?,
		})
	}

	async fn post<B, T>(&self, path: &[&str], body: &B) -> Result<T, ServiceError>
	where
		B: Serialize + Sync + ?Sized,
		T: DeserializeOwned,
	{
		self.send(self.client.post(self.root.api(path)?).json(body))
			.await
	}

	async fn send<T: DeserializeOwned>(&self, request: RequestBuilder) -> Result<T, ServiceError> {
		let response = request
			.send()
			.await
			.map_err(|error| ServiceError::from_transport(&error))?;
		read_reply(response).await
	}
}

/// The query of `GET /api/v1/places`.
#[derive(Serialize)]
struct PlaceListQuery {
	limit: u32,
	#[serde(skip_serializing_if = "Option::is_none")]
	cursor: Option<String>,
}

#[async_trait]
impl LocationService for HttpLocationService {
	async fn convert(&self, request: &ConversionRequest) -> Result<ConversionResult, ServiceError> {
		self.post(&["conversions"], request).await
	}

	async fn distance(&self, request: &DistanceRequest) -> Result<DistanceResult, ServiceError> {
		self.post(&["geodesy", "distance"], request).await
	}

	async fn destination(
		&self,
		request: &DestinationRequest,
	) -> Result<DestinationResult, ServiceError> {
		self.post(&["geodesy", "destination"], request).await
	}

	async fn area(&self, request: &AreaRequest) -> Result<AreaResult, ServiceError> {
		self.post(&["geodesy", "area"], request).await
	}

	async fn list_places(
		&self,
		limit: u32,
		cursor: Option<String>,
	) -> Result<PlaceList, ServiceError> {
		let query = PlaceListQuery { limit, cursor };
		self.send(self.client.get(self.root.api(&["places"])?).query(&query))
			.await
	}

	async fn get_place(&self, id: &str) -> Result<Place, ServiceError> {
		self.send(self.client.get(self.root.api(&["places", id])?))
			.await
	}

	async fn create_place(&self, place: &PlaceCreate) -> Result<Place, ServiceError> {
		self.post(&["places"], place).await
	}

	async fn update_place(&self, id: &str, patch: &PlacePatch) -> Result<Place, ServiceError> {
		self.send(
			self.client
				.patch(self.root.api(&["places", id])?)
				.json(patch),
		)
		.await
	}

	async fn delete_place(&self, id: &str) -> Result<(), ServiceError> {
		self.send(self.client.delete(self.root.api(&["places", id])?))
			.await
	}

	async fn nearby_places(&self, query: &NearbyQuery) -> Result<NearbyPlaceList, ServiceError> {
		self.send(
			self.client
				.get(self.root.api(&["places", "nearby"])?)
				.query(query),
		)
		.await
	}

	async fn submit_batch(&self, request: &BatchConversionRequest) -> Result<Job, ServiceError> {
		self.post(&["conversions", "batch"], request).await
	}

	async fn get_job(&self, id: &str) -> Result<Job, ServiceError> {
		self.send(self.client.get(self.root.api(&["jobs", id])?))
			.await
	}

	async fn job_result(&self, id: &str) -> Result<JobResult, ServiceError> {
		self.send(self.client.get(self.root.api(&["jobs", id, "result"])?))
			.await
	}

	async fn cancel_job(&self, id: &str) -> Result<Job, ServiceError> {
		self.send(self.client.delete(self.root.api(&["jobs", id])?))
			.await
	}
}

/// [`EventConnector`] over HTTP: `GET /api/v1/events`, with no bound on the whole request, since
/// the stream is long-lived.
#[derive(Debug, Clone)]
pub struct HttpEventConnector {
	client: Client,
	root: ServiceRoot,
}

impl HttpEventConnector {
	/// `base_url` is the service's root, as in [`HttpClientConfig`].
	///
	/// # Errors
	/// When the base URL cannot carry a path, or the HTTP client cannot be built.
	pub fn new(base_url: &Url) -> Result<Self, HttpClientError> {
		Ok(Self {
			client: build_client(client_builder())?,
			root: ServiceRoot::new(base_url)?,
		})
	}
}

#[async_trait]
impl EventConnector for HttpEventConnector {
	async fn connect(&self, last_event_id: Option<u64>) -> Result<ByteStream, ServiceError> {
		let mut request = self
			.client
			.get(self.root.api(&["events"])?)
			.header(header::ACCEPT, "text/event-stream");
		if let Some(id) = last_event_id {
			request = request.header("Last-Event-ID", id.to_string());
		}
		let response = request
			.send()
			.await
			.map_err(|error| ServiceError::from_transport(&error))?;
		if !response.status().is_success() {
			return Err(ServiceError::from_rejection(response).await);
		}
		Ok(response
			.bytes_stream()
			.map_err(|error| ServiceError::from_transport(&error))
			.boxed())
	}
}

/// What both clients share: no proxy, whatever the environment says, and the connect timeout.
fn client_builder() -> ClientBuilder {
	Client::builder()
		.no_proxy()
		.connect_timeout(CONNECT_TIMEOUT)
}

fn build_client(builder: ClientBuilder) -> Result<Client, HttpClientError> {
	builder.build().map_err(HttpClientError::Build)
}

/// The service's root URL, below which the API paths are built segment by segment.
#[derive(Debug, Clone)]
struct ServiceRoot(Url);

impl ServiceRoot {
	fn new(base_url: &Url) -> Result<Self, HttpClientError> {
		if base_url.cannot_be_a_base() {
			return Err(HttpClientError::UnsupportedUrl);
		}
		Ok(Self(base_url.clone()))
	}

	/// The URL of `/api/v1/<segments>`. Each segment is percent-encoded, `/` included, so an id
	/// cannot add segments, and none can remove one: `url` drops a `.` or `..` segment, as URL paths
	/// resolve it away, so such a path is answered as the service answers an unknown id, a 404
	/// problem, without a request. No resource has either id.
	fn api(&self, segments: &[&str]) -> Result<Url, ServiceError> {
		if segments
			.iter()
			.any(|segment| matches!(*segment, "." | ".."))
		{
			return Err(ServiceError::not_found());
		}
		let mut url = self.0.clone();
		url.path_segments_mut()
			.expect("a root that can be a base, as `new` checked")
			.pop_if_empty()
			.extend(["api", "v1"])
			.extend(segments);
		Ok(url)
	}
}
