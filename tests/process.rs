//! The `readtube` executable itself: arguments, standard streams and exit codes.

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn readtube(args: &[&str], stdin: Option<&str>) -> Output {
	let mut child = Command::new(env!("CARGO_BIN_EXE_readtube"))
		.args(args)
		.env("READTUBE_NO_CACHE", "1")
		.stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn()
		.unwrap();
	if let Some(input) = stdin {
		child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
	}
	child.wait_with_output().unwrap()
}

fn text(bytes: &[u8]) -> String {
	String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn version() {
	let output = readtube(&["--version"], None);
	assert_eq!(output.status.code(), Some(0));
	assert_eq!(text(&output.stdout), format!("{}\n", env!("CARGO_PKG_VERSION")));
	assert_eq!(text(&output.stderr), "");
}

#[test]
fn usage_errors_exit_with_2_and_keep_stdout_clean() {
	let output = readtube(&["not a video"], None);
	assert_eq!(output.status.code(), Some(2));
	assert_eq!(text(&output.stdout), "");
	assert!(text(&output.stderr).contains("[INVALID_VIDEO_ID]"));
	let unknown = readtube(&["--nope"], None);
	assert_eq!(unknown.status.code(), Some(2));
	assert!(text(&unknown.stderr).ends_with("Run \"readtube --help\" for usage.\n"));
}

#[test]
fn reads_stdin() {
	let output = readtube(&[], Some("https://example.com/not-youtube\n"));
	assert_eq!(output.status.code(), Some(2));
	assert!(text(&output.stderr).contains("example.com"));
	let empty = readtube(&[], Some(""));
	assert_eq!(empty.status.code(), Some(2));
	assert!(text(&empty.stderr).contains("No video URL or ID given."));
}

#[test]
fn help_goes_to_stdout() {
	let output = readtube(&["-h"], None);
	assert_eq!(output.status.code(), Some(0));
	assert!(text(&output.stdout).starts_with("readtube – YouTube transcript and subtitle downloader"));
}
