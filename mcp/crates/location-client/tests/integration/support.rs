//! Shared helpers: the service instance under test, unique places, bounded waits.

use std::{
	future::Future,
	sync::atomic::{AtomicU32, Ordering},
	time::{Duration, SystemTime, UNIX_EPOCH},
};

use location_client::{
	http::{HttpClientConfig, HttpLocationService},
	places::PlaceCreate,
};
use reqwest::Url;

/// The service instance `scripts/test.sh` starts for these tests, on the `location_test` database.
const SERVICE_URL: &str = "http://127.0.0.1:43263";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const DEADLINE: Duration = Duration::from_secs(20);

pub fn service_url() -> Url {
	SERVICE_URL.parse().expect("service URL")
}

pub fn client(base_url: Url, request_timeout: Duration) -> HttpLocationService {
	HttpLocationService::new(&HttpClientConfig {
		base_url,
		request_timeout,
	})
	.expect("client")
}

pub fn service() -> HttpLocationService {
	client(service_url(), REQUEST_TIMEOUT)
}

/// A place no other test and no earlier run uses: the database is shared and never emptied, so
/// the name carries a unique suffix and the point is one of its own.
pub fn unique_place(prefix: &str) -> PlaceCreate {
	static COUNTER: AtomicU32 = AtomicU32::new(0);
	let count = COUNTER.fetch_add(1, Ordering::Relaxed);
	let nanos = SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.expect("clock after 1970")
		.as_nanos();
	let spread = f64::from(u32::try_from(nanos % 1_000_000).expect("below a million"));
	PlaceCreate {
		name: format!("{prefix} {nanos:x}-{count}"),
		description: None,
		latitude: -60.0 + spread / 10_000.0,
		longitude: -170.0 + f64::from(count) / 1000.0 + spread / 4000.0,
		height: 0.0,
		tags: vec!["test".to_owned()],
	}
}

/// Fails the test instead of hanging it.
pub async fn within<T>(what: &str, future: impl Future<Output = T>) -> T {
	tokio::time::timeout(DEADLINE, future)
		.await
		.unwrap_or_else(|_| panic!("timed out: {what}"))
}
