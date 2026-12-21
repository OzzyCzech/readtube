//! CLI behavior the golden scenarios do not cover: the cache, interrupts, timeouts, failing
//! output and the headers sent to YouTube.

mod common;

use common::Recorder;
use readtube::cli::run::{Cache, VERSION, exit, run};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;

fn argv(args: &[&str]) -> Vec<String> {
	args.iter().map(|s| s.to_string()).collect()
}

struct Captured {
	code: i32,
	stdout: String,
	stderr: String,
	requests: Vec<Value>,
}

fn cli(args: &[&str], setup: impl FnOnce(&mut Recorder)) -> Captured {
	let mut io = Recorder::new(None);
	setup(&mut io);
	let code = run(&argv(args), &io);
	Captured {
		code,
		stdout: io.stdout.borrow().clone(),
		stderr: io.stderr.borrow().clone(),
		requests: io.transport.requests.lock().unwrap().clone(),
	}
}

fn multi() -> Recorder {
	Recorder::new(Some(&json!({ "player": { "fixture": "player-multi.json" } })))
}

fn requested_ids(requests: &[Value]) -> Vec<String> {
	requests
		.iter()
		.filter_map(|r| r.get("body").and_then(Value::as_str))
		.map(|body| serde_json::from_str::<Value>(body).unwrap()["videoId"].as_str().unwrap().to_string())
		.collect()
}

/// An in-memory cache that records what the CLI does with it.
#[derive(Default)]
struct MemoryCache {
	entries: RefCell<HashMap<String, String>>,
	writes: RefCell<Vec<String>>,
}

#[derive(Clone)]
struct Shared(Rc<MemoryCache>);

impl Cache for Shared {
	fn get(&self, key: &str) -> Result<Option<String>, String> {
		Ok(self.0.entries.borrow().get(key).cloned())
	}
	fn set(&self, key: &str, value: &str) -> Result<(), String> {
		self.0.writes.borrow_mut().push(key.to_string());
		self.0.entries.borrow_mut().insert(key.to_string(), value.to_string());
		Ok(())
	}
}

struct Fixed(Result<Option<String>, String>, Result<(), String>);

impl Cache for Fixed {
	fn get(&self, _: &str) -> Result<Option<String>, String> {
		self.0.clone()
	}
	fn set(&self, _: &str, _: &str) -> Result<(), String> {
		self.1.clone()
	}
}

#[test]
fn a_cached_transcript_needs_no_requests_in_any_format() {
	let cache = Shared(Rc::default());
	let first = cli(&["jNQXAC9IVRw"], |io| io.cache = Some(Box::new(cache.clone())));
	assert_eq!(first.requests.len(), 3);
	let again = cli(&["https://youtu.be/jNQXAC9IVRw"], |io| io.cache = Some(Box::new(cache.clone())));
	assert_eq!((again.code, &again.stdout, &again.stderr), (first.code, &first.stdout, &first.stderr));
	assert!(again.requests.is_empty());
	let markdown = cli(&["jNQXAC9IVRw", "--md", "-t"], |io| io.cache = Some(Box::new(cache.clone())));
	assert!(markdown.stdout.starts_with("# Me at the zoo"));
	assert!(markdown.requests.is_empty());
	let json = cli(&["jNQXAC9IVRw", "--json"], |io| io.cache = Some(Box::new(cache.clone())));
	let fresh = cli(&["jNQXAC9IVRw", "--json"], |_| {});
	assert_eq!(json.stdout, fresh.stdout);
}

#[test]
fn the_key_holds_the_version_and_everything_that_selects_the_track() {
	let cache = Shared(Rc::default());
	cli(&["jNQXAC9IVRw", "--list"], |io| io.cache = Some(Box::new(cache.clone())));
	let mut io = multi();
	io.cache = Some(Box::new(cache.clone()));
	run(&argv(&["jNQXAC9IVRw", "-l", "en", "-g"]), &io);
	let keys: Vec<Value> = cache.0.writes.borrow().iter().map(|key| serde_json::from_str(key).unwrap()).collect();
	assert_eq!(
		keys,
		[
			json!({ "version": VERSION, "mode": "list", "id": "jNQXAC9IVRw" }),
			json!({ "version": VERSION, "mode": "transcript", "id": "jNQXAC9IVRw", "languages": ["en"], "generatedOnly": true }),
		]
	);
	assert_eq!(
		cache.0.writes.borrow()[1],
		format!(
			r#"{{"version":"{VERSION}","mode":"transcript","id":"jNQXAC9IVRw","languages":["en"],"generatedOnly":true}}"#
		)
	);
	let plain = cli(&["jNQXAC9IVRw"], |io| io.cache = Some(Box::new(cache.clone())));
	let english = cli(&["jNQXAC9IVRw", "--lang", "en"], |io| io.cache = Some(Box::new(cache.clone())));
	assert_eq!(requested_ids(&plain.requests), ["jNQXAC9IVRw"]);
	assert_eq!(requested_ids(&english.requests), ["jNQXAC9IVRw"]);
}

#[test]
fn no_cache_fetches_again_and_refreshes_the_entry() {
	let cache = Shared(Rc::default());
	cli(&["jNQXAC9IVRw"], |io| io.cache = Some(Box::new(cache.clone())));
	let again = cli(&["jNQXAC9IVRw", "--no-cache"], |io| io.cache = Some(Box::new(cache.clone())));
	assert_eq!(again.code, exit::OK);
	assert_eq!(requested_ids(&again.requests), ["jNQXAC9IVRw"]);
	assert_eq!(cache.0.writes.borrow().len(), 2);
}

#[test]
fn failures_are_not_cached() {
	let cache = Shared(Rc::default());
	let mut io = Recorder::new(Some(&json!({ "player": { "fixture": "player-no-captions.json" } })));
	io.cache = Some(Box::new(cache.clone()));
	assert_eq!(run(&argv(&["jNQXAC9IVRw"]), &io), exit::NOT_FOUND);
	assert!(cache.0.writes.borrow().is_empty());
}

#[test]
fn a_broken_cache_behaves_like_no_cache() {
	let expected = cli(&["jNQXAC9IVRw"], |_| {});
	let broken = || Fixed(Err("EACCES: permission denied".into()), Err("EROFS: read-only file system".into()));
	let result = cli(&["jNQXAC9IVRw"], |io| io.cache = Some(Box::new(broken())));
	assert_eq!((result.code, &result.stdout, &result.stderr), (expected.code, &expected.stdout, &expected.stderr));
	for entry in ["{\"video\":", "null", "{\"video\":{\"id\":\"x\"}}", "[]", "{\"video\":{\"id\":\"x\",\"url\":\"u\"}}"]
	{
		let garbled = cli(&["jNQXAC9IVRw"], |io| io.cache = Some(Box::new(Fixed(Ok(Some(entry.into())), Ok(())))));
		assert_eq!(garbled.stdout, expected.stdout, "{entry}");
		assert_eq!(garbled.code, expected.code);
	}
	let verbose = cli(&["jNQXAC9IVRw", "-v"], |io| io.cache = Some(Box::new(broken())));
	assert!(verbose.stderr.contains("readtube: cache read failed: EACCES: permission denied\n"));
	assert!(verbose.stderr.contains("readtube: cache write failed: EROFS: read-only file system\n"));
}

#[test]
fn verbose_says_when_a_result_comes_from_the_cache() {
	let cache = Shared(Rc::default());
	cli(&["jNQXAC9IVRw"], |io| io.cache = Some(Box::new(cache.clone())));
	let result = cli(&["jNQXAC9IVRw", "-v"], |io| io.cache = Some(Box::new(cache.clone())));
	assert!(result.stderr.contains("readtube: from the cache\n"), "{}", result.stderr);
	assert!(result.stderr.contains("readtube: selected en (manual), 6 segments in "));
	assert!(!result.stderr.contains("GET "));
	let two = cli(&["jNQXAC9IVRw", "dQw4w9WgXcQ", "-v"], |io| io.cache = Some(Box::new(cache.clone())));
	assert!(two.stderr.starts_with("readtube: jNQXAC9IVRw: from the cache\n"), "{}", two.stderr);
}

#[test]
fn an_interrupt_stops_with_exit_code_130() {
	let result = cli(&["jNQXAC9IVRw"], |io| io.abort = Some(AtomicBool::new(true)));
	assert_eq!(result.code, exit::ABORTED);
	assert_eq!(result.stdout, "");
	assert_eq!(result.stderr, "readtube: The operation was aborted. [ABORTED]\n");
	let verbose = cli(&["jNQXAC9IVRw", "-v"], |io| io.abort = Some(AtomicBool::new(true)));
	assert!(verbose.stderr.ends_with("readtube: cause: Interrupted\n"), "{}", verbose.stderr);
	let several = cli(&["jNQXAC9IVRw", "dQw4w9WgXcQ", "aircAruvnKk"], |io| io.abort = Some(AtomicBool::new(true)));
	assert_eq!(several.code, exit::ABORTED);
	assert_eq!(
		several.stderr,
		"readtube: jNQXAC9IVRw: The operation was aborted. [ABORTED]\nreadtube: stopped; 2 more videos were not requested.\n"
	);
}

#[test]
fn an_interrupt_ends_the_wait_for_a_retry() {
	let mut io = Recorder::new(Some(&json!({ "watch": { "error": "socket hang up" } })));
	io.retry_delay = 10_000;
	io.abort = Some(AtomicBool::new(false));
	let started = std::time::Instant::now();
	let code = std::thread::scope(|scope| {
		let flag = io.abort.as_ref().unwrap();
		scope.spawn(move || {
			std::thread::sleep(std::time::Duration::from_millis(100));
			flag.store(true, std::sync::atomic::Ordering::SeqCst);
		});
		run(&argv(&["jNQXAC9IVRw"]), &io)
	});
	assert_eq!(code, exit::ABORTED);
	assert_eq!(*io.stderr.borrow(), "readtube: The operation was aborted. [ABORTED]\n");
	assert!(started.elapsed() < std::time::Duration::from_secs(5));
	assert_eq!(io.transport.requests.lock().unwrap().len(), 1);
}

#[test]
fn the_timeout_covers_the_waits_between_retries() {
	let mut io = Recorder::new(Some(&json!({ "watch": { "error": "socket hang up" } })));
	io.retry_delay = 10_000;
	let started = std::time::Instant::now();
	let code = run(&argv(&["jNQXAC9IVRw", "--timeout", "0.2"]), &io);
	assert_eq!(code, exit::NETWORK);
	assert_eq!(*io.stderr.borrow(), "readtube: The operation timed out after 200 ms. [TIMEOUT]\n");
	assert!(started.elapsed() < std::time::Duration::from_secs(5));
	assert_eq!(io.transport.requests.lock().unwrap().len(), 1);
}

#[test]
fn unexpected_errors_exit_with_1() {
	let result = cli(&["jNQXAC9IVRw"], |io| io.stdout_error = Some("disk full".into()));
	assert_eq!(result.code, exit::ERROR);
	assert_eq!(result.stderr, "readtube: unexpected error: disk full\n");
}

#[test]
fn sends_english_browser_headers_and_json() {
	let mut io = Recorder::new(None);
	io.transport.record_headers = true;
	run(&argv(&["jNQXAC9IVRw"]), &io);
	let requests = io.transport.requests.lock().unwrap();
	assert_eq!(requests.len(), 3);
	for request in requests.iter() {
		let headers = &request["headers"];
		assert_eq!(headers["accept-language"], "en-US,en;q=0.9");
		assert!(headers["user-agent"].as_str().unwrap().starts_with("Mozilla/5.0 "));
	}
	assert_eq!(requests[1]["headers"]["content-type"], "application/json");
	assert!(requests[0]["headers"].get("content-type").is_none());
	assert_eq!(
		requests[1]["body"],
		r#"{"context":{"client":{"clientName":"ANDROID","clientVersion":"20.10.38","hl":"en"}},"videoId":"jNQXAC9IVRw"}"#
	);
}
