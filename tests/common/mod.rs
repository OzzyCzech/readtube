//! A simulated YouTube and a recording process environment for running the CLI in tests.
#![allow(dead_code)]

use readtube::cli::run::{Cache, CliIo};
use readtube::http::{Request, Response, Transport, TransportError};
use readtube::youtube::url::Url;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

pub fn fixture(name: &str) -> String {
	std::fs::read_to_string(format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// Simulates YouTube from the route specs of a scenario (see the generator's description):
/// `{fixture, set?}`, `{body?, status?, headers?}`, `{error}`, `{sequence}`, `{byVideo, default}`.
pub struct Simulated {
	routes: Value,
	counters: Mutex<HashMap<usize, usize>>,
	pub requests: Mutex<Vec<Value>>,
	/// Also record the request headers (lowercase names).
	pub record_headers: bool,
}

impl Simulated {
	pub fn new(routes: Option<&Value>) -> Self {
		let route = |name: &str, default: &str| {
			routes.and_then(|r| r.get(name)).cloned().unwrap_or_else(|| json!({ "fixture": default }))
		};
		Simulated {
			routes: json!({
				"watch": route("watch", "watch.html"),
				"player": route("player", "player-zoo.json"),
				"captions": route("captions", "zoo-en.json3"),
			}),
			counters: Mutex::new(HashMap::new()),
			requests: Mutex::new(Vec::new()),
			record_headers: false,
		}
	}

	fn respond(&self, route: &Value, body: Option<&str>) -> Result<Response, TransportError> {
		if let Some(sequence) = route.get("sequence").and_then(Value::as_array) {
			let mut counters = self.counters.lock().unwrap();
			let counter = counters.entry(route as *const Value as usize).or_insert(0);
			let item = &sequence[(*counter).min(sequence.len() - 1)];
			*counter += 1;
			drop(counters);
			return self.respond(item, body);
		}
		if let Some(by_video) = route.get("byVideo") {
			let id = body
				.and_then(|b| serde_json::from_str::<Value>(b).ok())
				.and_then(|b| b.get("videoId").and_then(Value::as_str).map(str::to_string))
				.unwrap_or_default();
			return self.respond(by_video.get(&id).unwrap_or(&route["default"]), body);
		}
		if let Some(error) = route.get("error").and_then(Value::as_str) {
			return Err(TransportError::Network(error.to_string()));
		}
		if let Some(name) = route.get("fixture").and_then(Value::as_str) {
			let mut text = fixture(name);
			if let Some(set) = route.get("set").and_then(Value::as_object) {
				let mut data: Value = serde_json::from_str(&text).unwrap();
				for (pointer, value) in set {
					*data.pointer_mut(pointer).unwrap() = value.clone();
				}
				text = data.to_string();
			}
			return Ok(Response { status: 200, headers: Vec::new(), body: Ok(text) });
		}
		Ok(Response {
			status: route.get("status").and_then(Value::as_u64).unwrap_or(200) as u16,
			headers: route
				.get("headers")
				.and_then(Value::as_object)
				.map(|headers| headers.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string())).collect())
				.unwrap_or_default(),
			body: Ok(route.get("body").and_then(Value::as_str).unwrap_or("").to_string()),
		})
	}
}

impl Transport for Simulated {
	fn send(&self, request: &Request, _: Instant, abort: Option<&AtomicBool>) -> Result<Response, TransportError> {
		let mut record = json!({ "method": request.method, "url": request.url });
		if let Some(body) = &request.body {
			record["body"] = json!(body);
		}
		if let Some(cookie) = request.header("cookie") {
			record["cookie"] = json!(cookie);
		}
		if self.record_headers {
			let headers: serde_json::Map<String, Value> =
				request.headers.iter().map(|(name, value)| (name.to_ascii_lowercase(), json!(value))).collect();
			record["headers"] = Value::Object(headers);
		}
		self.requests.lock().unwrap().push(record);
		if abort.is_some_and(|abort| abort.load(std::sync::atomic::Ordering::SeqCst)) {
			return Err(TransportError::Aborted);
		}
		let url = Url::parse(&request.url, None).unwrap();
		let route = match (url.origin().as_str(), url.path.as_str()) {
			("https://www.youtube.com", "/watch") => &self.routes["watch"],
			("https://www.youtube.com", "/youtubei/v1/player") => &self.routes["player"],
			("https://www.youtube.com", "/api/timedtext") => &self.routes["captions"],
			_ => return Err(TransportError::Network(format!("Unexpected request to {}", url.href()))),
		};
		self.respond(route, request.body.as_deref())
	}
}

/// A process environment that records everything.
pub struct Recorder {
	pub transport: Simulated,
	pub stdin: Option<String>,
	pub directories: Vec<String>,
	pub directory_error: bool,
	pub stdout: RefCell<String>,
	pub stderr: RefCell<String>,
	pub files: RefCell<Vec<(String, String)>>,
	pub made: RefCell<Vec<String>>,
	pub cache: Option<Box<dyn Cache>>,
	pub abort: Option<AtomicBool>,
	pub retry_delay: u64,
	/// Makes stdout fail with this message.
	pub stdout_error: Option<String>,
}

impl Recorder {
	pub fn new(routes: Option<&Value>) -> Self {
		Recorder {
			transport: Simulated::new(routes),
			stdin: None,
			directories: Vec::new(),
			directory_error: false,
			stdout: RefCell::default(),
			stderr: RefCell::default(),
			files: RefCell::default(),
			made: RefCell::default(),
			cache: None,
			abort: None,
			retry_delay: 0,
			stdout_error: None,
		}
	}
}

impl CliIo for Recorder {
	fn stdout(&self, text: &str) -> Result<(), String> {
		if let Some(error) = &self.stdout_error {
			return Err(error.clone());
		}
		self.stdout.borrow_mut().push_str(text);
		Ok(())
	}
	fn stderr(&self, text: &str) {
		self.stderr.borrow_mut().push_str(text);
	}
	fn read_stdin(&self) -> Result<String, String> {
		Ok(self.stdin.clone().unwrap_or_default())
	}
	fn write_file(&self, path: &str, content: &str) -> Result<(), String> {
		self.files.borrow_mut().push((path.to_string(), content.to_string()));
		Ok(())
	}
	fn is_directory(&self, path: &str) -> Result<bool, String> {
		if self.directory_error {
			return Err("EACCES".to_string());
		}
		Ok(self.directories.iter().any(|dir| dir == path))
	}
	fn make_directory(&self, path: &str) -> Result<(), String> {
		self.made.borrow_mut().push(path.to_string());
		Ok(())
	}
	fn transport(&self) -> &dyn Transport {
		&self.transport
	}
	fn abort(&self) -> Option<&AtomicBool> {
		self.abort.as_ref()
	}
	fn cache(&self) -> Option<&dyn Cache> {
		self.cache.as_deref()
	}
	fn retry_delay_ms(&self) -> u64 {
		self.retry_delay
	}
}
