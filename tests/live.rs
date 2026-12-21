//! Live tests against YouTube. They run only with READTUBE_LIVE=1, never in CI (YouTube
//! rate-limits): `READTUBE_LIVE=1 cargo test --test live`. Keep them few.

use readtube::cli::run::{CliIo, exit, run};
use readtube::http::{HttpTransport, Transport};
use std::cell::RefCell;

struct Live {
	transport: HttpTransport,
	stdout: RefCell<String>,
	stderr: RefCell<String>,
}

impl CliIo for Live {
	fn stdout(&self, text: &str) -> Result<(), String> {
		self.stdout.borrow_mut().push_str(text);
		Ok(())
	}
	fn stderr(&self, text: &str) {
		self.stderr.borrow_mut().push_str(text);
	}
	fn read_stdin(&self) -> Result<String, String> {
		Ok(String::new())
	}
	fn write_file(&self, _: &str, _: &str) -> Result<(), String> {
		Err("not in live tests".into())
	}
	fn is_directory(&self, _: &str) -> Result<bool, String> {
		Ok(false)
	}
	fn make_directory(&self, _: &str) -> Result<(), String> {
		Err("not in live tests".into())
	}
	fn transport(&self) -> &dyn Transport {
		&self.transport
	}
}

fn live(args: &[&str]) -> Option<(i32, String, String)> {
	if std::env::var("READTUBE_LIVE").ok().as_deref() != Some("1") {
		eprintln!("skipped: set READTUBE_LIVE=1 to run against YouTube");
		return None;
	}
	let io = Live {
		transport: HttpTransport::new(&|name| std::env::var(name).ok()),
		stdout: RefCell::default(),
		stderr: RefCell::default(),
	};
	let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
	let code = run(&argv, &io);
	Some((code, io.stdout.into_inner(), io.stderr.into_inner()))
}

#[test]
fn fetches_a_manual_transcript() {
	let Some((code, stdout, stderr)) = live(&["https://youtu.be/jNQXAC9IVRw", "--md"]) else { return };
	assert_eq!(code, exit::OK, "{stderr}");
	assert!(stdout.starts_with("# Me at the zoo\n"), "{stdout}");
	assert!(stdout.contains("elephants"));
}

#[test]
fn lists_tracks_and_reads_chapters() {
	let Some((code, stdout, stderr)) = live(&["aircAruvnKk", "--metadata", "--json"]) else { return };
	assert_eq!(code, exit::OK, "{stderr}");
	let metadata: serde_json::Value = serde_json::from_str(&stdout).unwrap();
	assert!(metadata["chapters"].as_array().is_some_and(|chapters| chapters.len() >= 3), "{stdout}");
}
