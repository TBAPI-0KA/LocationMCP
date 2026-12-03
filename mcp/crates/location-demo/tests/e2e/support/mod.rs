//! What the scenarios share: the four targets, a host connected to one of them, and the deadline.

mod terminal;
mod user;

use std::{
	fmt,
	future::Future,
	panic::{self, AssertUnwindSafe},
	path::{Path, PathBuf},
	sync::{
		Arc, Mutex, MutexGuard, PoisonError,
		atomic::{AtomicU32, Ordering},
	},
	time::{Duration, SystemTime, UNIX_EPOCH},
};

use futures::FutureExt;
use location_demo::{
	cancellation::Cancellation,
	client::{DemoClient, Era},
	commands,
	config::Config,
	connection::{self, RmcpConnection, Transport},
	session::{Outcome, Session},
};
use serde_json::{Value, json};

pub use self::{
	terminal::RecordingTerminal,
	user::{ScriptedUser, accept, decline, form},
};

/// The tools of every client; a 2025-11-25 client that declares sampling also gets
/// `describe_place`.
pub const TOOLS: [&str; 11] = [
	"convert_coordinates",
	"convert_file",
	"convert_points",
	"create_place",
	"delete_place",
	"find_destination",
	"find_nearby_places",
	"list_places",
	"measure_area",
	"measure_distance",
	"update_place",
];

/// How long any wait on a condition may take.
pub const DEADLINE: Duration = Duration::from_secs(30);

/// How long [`Host::until_printed`] waits over stdio before it does its action again.
const RETRY: Duration = Duration::from_secs(1);

/// A transport and a protocol revision.
#[derive(Debug, Clone, Copy)]
pub struct Target {
	pub transport: Transport,
	pub era: Era,
}

impl Target {
	pub fn stdio_2026_07_28() -> Self {
		Self::new(Transport::Stdio, Era::Modern)
	}

	pub fn stdio_2025_11_25() -> Self {
		Self::new(Transport::Stdio, Era::Legacy)
	}

	pub fn http_2026_07_28() -> Self {
		Self::new(Transport::Http, Era::Modern)
	}

	pub fn http_2025_11_25() -> Self {
		Self::new(Transport::Http, Era::Legacy)
	}

	fn new(transport: Transport, era: Era) -> Self {
		Self { transport, era }
	}

	pub fn legacy(self) -> bool {
		self.era == Era::Legacy
	}

	pub fn stdio(self) -> bool {
		self.transport == Transport::Stdio
	}

	/// The revision as `--protocol` takes it.
	pub fn revision(self) -> &'static str {
		match self.era {
			Era::Modern => "2026-07-28",
			Era::Legacy => "2025-11-25",
		}
	}

	/// The server, as `config/location-demo.local.toml` names it: the stack's MCP container, or
	/// the packaged server started in the repository root.
	fn server(self) -> connection::Target {
		let path = repository().join("config/location-demo.local.toml");
		let config = Config::load(&path).expect("the demo host's configuration");
		match self.transport {
			Transport::Stdio => connection::Target::Stdio {
				binary: config.stdio.binary,
				config: config.stdio.config,
				working_directory: repository(),
			},
			Transport::Http => connection::Target::Http {
				url: config.http.url,
			},
		}
	}
}

impl fmt::Display for Target {
	fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
		let transport = match self.transport {
			Transport::Stdio => "stdio",
			Transport::Http => "http",
		};
		write!(formatter, "{transport} {}", self.revision())
	}
}

/// The demo host's client connected to a target: the session that runs commands, the scripted
/// user, and the terminal that records what is printed.
pub struct Host {
	pub target: Target,
	pub connection: Arc<RmcpConnection>,
	pub session: Session,
	pub user: Arc<ScriptedUser>,
	pub terminal: Arc<RecordingTerminal>,
	/// The ids of the places [`Self::create_place`] created, deleted by [`Self::close`].
	places: Mutex<Vec<String>>,
}

/// A place a scenario created.
pub struct Place {
	pub id: String,
	pub name: String,
}

impl Place {
	pub fn uri(&self) -> String {
		format!("location://places/{}", self.id)
	}
}

/// How a command ended, and the lines printed while it ran, notifications among them.
pub struct Output {
	pub outcome: Outcome,
	pub lines: Vec<String>,
}

impl Output {
	/// Fails the test unless the command succeeded.
	pub fn succeeded(self) -> Self {
		self.ended(Outcome::Succeeded)
	}

	/// Fails the test unless the command failed.
	pub fn failed(self) -> Self {
		self.ended(Outcome::Failed)
	}

	fn ended(self, outcome: Outcome) -> Self {
		assert_eq!(self.outcome, outcome, "{}", self.text());
		self
	}

	/// The lines that are the command's own, without the notifications printed meanwhile.
	pub fn own(&self) -> Vec<&str> {
		self.lines
			.iter()
			.map(String::as_str)
			.filter(|line| !is_notification(line))
			.collect()
	}

	/// The first line that is a JSON object: a tool result's copy of its structured content.
	pub fn json(&self) -> Value {
		self.lines
			.iter()
			.find_map(|line| {
				serde_json::from_str::<Value>(line)
					.ok()
					.filter(Value::is_object)
			})
			.unwrap_or_else(|| panic!("no JSON object among:\n{}", self.text()))
	}

	/// Whether a line contains `part`.
	pub fn contains(&self, part: &str) -> bool {
		self.lines.iter().any(|line| line.contains(part))
	}

	pub fn text(&self) -> String {
		self.lines.join("\n")
	}
}

impl Host {
	/// Connects to `target`, declaring `roots` on 2025-11-25.
	pub async fn connect(target: Target, roots: &[PathBuf]) -> Self {
		let user = Arc::new(ScriptedUser::default());
		let terminal = Arc::new(RecordingTerminal::default());
		let client = DemoClient::new(target.era, user.clone(), terminal.clone(), roots);
		let connected = within(
			&format!("connecting to {target}"),
			RmcpConnection::connect(&target.server(), client, terminal.clone()),
		)
		.await;
		let connection = match connected {
			Ok(connection) => Arc::new(connection),
			Err(error) => panic!(
				"cannot connect to {target}: {error}\n{}",
				error.server_output.join("\n")
			),
		};
		let session = Session::new(connection.clone(), user.clone(), terminal.clone());
		Self {
			target,
			connection,
			session,
			user,
			terminal,
			places: Mutex::new(Vec::new()),
		}
	}

	/// Runs `line` as the session runs a line, within the deadline.
	pub async fn run(&self, line: &str) -> Output {
		let command = commands::parse_line(line)
			.expect("a valid command")
			.expect("a command, not a blank line");
		let mark = self.terminal.mark();
		let outcome = within(line, self.session.run(&command, &Cancellation::new())).await;
		Output {
			outcome,
			lines: self.terminal.since(mark),
		}
	}

	/// `call <tool> <arguments>`.
	pub async fn call(&self, tool: &str, arguments: &Value) -> Output {
		self.run(&format!("call {tool} {arguments}")).await
	}

	/// Creates a place at `latitude` and `longitude`, named after `scenario`, the target and a
	/// unique token at its start; [`Self::close`] deletes it.
	pub async fn create_place(&self, scenario: &str, latitude: f64, longitude: f64) -> Place {
		let name = format!("e2e-{} {scenario} {}", unique(), self.target);
		let arguments = json!({ "name": name, "latitude": latitude, "longitude": longitude });
		let created = self
			.call("create_place", &arguments)
			.await
			.succeeded()
			.json();
		let id = created["id"].as_str().expect("the place's id").to_owned();
		lock(&self.places).push(id.clone());
		Place { id, name }
	}

	/// Does `action` until a notification that `matches` is printed after it, within the deadline,
	/// and returns the line; over stdio, again every [`RETRY`].
	pub async fn until_printed(
		&self,
		mut action: impl AsyncFnMut(),
		matches: impl Fn(&str) -> bool,
	) -> String {
		if !self.target.stdio() {
			let mark = self.terminal.mark();
			action().await;
			return self
				.terminal
				.expect_line(mark, "notification", matches)
				.await;
		}
		// Until a fresh stdio server's event feed first connects, a call that waits for its job
		// reads the job once per poll interval, and a short batch can end before any read finds
		// progress to report.
		within("a notification over stdio", async {
			loop {
				let mark = self.terminal.mark();
				action().await;
				let printed = self.terminal.printed(mark, &matches);
				if let Ok(line) = tokio::time::timeout(RETRY, printed).await {
					return line;
				}
			}
		})
		.await
	}

	/// Deletes the places the host created, confirming each deletion, and closes the connection.
	pub async fn close(&self) {
		let places = std::mem::take(&mut *lock(&self.places));
		for id in places {
			self.user.forget();
			self.user.answer(accept(json!({ "confirm": true })));
			// A place the scenario deleted itself is unknown by now.
			self.call("delete_place", &json!({ "id": id })).await;
		}
		self.user.forget();
		self.session.subscriptions().close().await;
		self.connection.close().await;
	}
}

/// Runs `scenario` on a host connected to `target`, then deletes the places it created and closes
/// the connection, also when the scenario fails.
pub async fn run(target: Target, scenario: impl AsyncFnOnce(&Host)) {
	let host = Host::connect(target, &[]).await;
	let result = AssertUnwindSafe(scenario(&host)).catch_unwind().await;
	host.close().await;
	if let Err(failure) = result {
		panic::resume_unwind(failure);
	}
}

/// `future`, which fails the test unless it ends within the deadline; `what` names it.
pub async fn within<T>(what: &str, future: impl Future<Output = T>) -> T {
	tokio::time::timeout(DEADLINE, future)
		.await
		.unwrap_or_else(|_| panic!("not within {DEADLINE:?}: {what}"))
}

/// The repository root.
pub fn repository() -> PathBuf {
	dunce::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."))
		.expect("the repository")
}

/// Whether the client printed `line` for a notification: progress, a log message or a change.
pub fn is_notification(line: &str) -> bool {
	["progress ", "log ", "changed: "]
		.iter()
		.any(|prefix| line.starts_with(prefix))
}

/// Fails the test unless `value` is a number within `tolerance` of `expected`.
#[track_caller]
pub fn assert_near(value: &Value, expected: f64, tolerance: f64) {
	let actual = value
		.as_f64()
		.unwrap_or_else(|| panic!("{value} is no number"));
	assert!(
		(actual - expected).abs() <= tolerance,
		"{actual} is not within {tolerance} of {expected}"
	);
}

/// A token no other run or test uses: the time in milliseconds and a count.
fn unique() -> String {
	static COUNT: AtomicU32 = AtomicU32::new(0);
	let now = SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.expect("a clock after 1970");
	format!(
		"{:x}-{}",
		now.as_millis(),
		COUNT.fetch_add(1, Ordering::Relaxed)
	)
}

/// `mutex`, locked; a test that panicked while holding it left nothing half-done.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
	mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
