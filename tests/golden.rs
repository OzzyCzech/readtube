//! Behavior parity with ReadTube 0.6 (TypeScript).
//!
//! `tests/golden/cli.json` holds CLI scenarios recorded from the TypeScript implementation with
//! a simulated YouTube: arguments, standard input and YouTube's responses, and what came out:
//! the exit code, stdout, stderr, the files written and the requests sent. Every scenario runs
//! here through `run()` with the same simulated YouTube and must produce the same bytes.
//! `tests/golden/functions.json` does the same for URL parsing, chapters, file names, text
//! normalization, caption URLs and caption parsing.
//!
//! The values were recorded from tag v0.6.0 by running its `run(argv, io)` and functions with the
//! same mocked YouTube under Bun, then patched by hand in two places: an unknown short option in
//! a group gets Node.js's message (`Unknown option '-x'`, Bun's differs), and a lone surrogate
//! from `&#xD800;` is U+FFFD (a Rust string cannot hold one). The recorded values are the
//! contract; change them only for an intended change of behavior.

mod common;

use common::Recorder;
use readtube::cli::run::{VERSION, file_name, run};
use readtube::youtube::captions::{caption_url, normalize_text, parse_captions};
use readtube::youtube::chapters::parse_chapters;
use readtube::youtube::video_id::parse_video_id;
use serde_json::{Value, json};

fn golden(name: &str) -> Value {
	let path = format!("{}/tests/golden/{name}", env!("CARGO_MANIFEST_DIR"));
	serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

fn normalize_times(text: &str) -> String {
	let mut out = String::new();
	let mut rest = text;
	while let Some(index) = rest.find(" ms") {
		let before = &rest[..index];
		let digits = before.len() - before.trim_end_matches(|c: char| c.is_ascii_digit()).len();
		if digits > 0 {
			out.push_str(&before[..before.len() - digits]);
			out.push('N');
		} else {
			out.push_str(before);
		}
		out.push_str(" ms");
		rest = &rest[index + 3..];
	}
	out.push_str(rest);
	out
}

fn strings(value: &Value) -> Vec<String> {
	value.as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect()
}

#[test]
fn cli_scenarios_match_readtube_0_6() {
	let cases = golden("cli.json");
	let mut failures = Vec::new();
	for case in cases.as_array().unwrap() {
		let name = case["name"].as_str().unwrap();
		let mut io = Recorder::new(case.get("routes"));
		io.stdin = case.get("stdin").and_then(Value::as_str).map(str::to_string);
		io.directories = case.get("directories").map(strings).unwrap_or_default();
		io.directory_error = case.get("directoryError").and_then(Value::as_bool).unwrap_or(false);
		let argv = strings(&case["argv"]);
		let code = run(&argv, &io);

		let expect = &case["expect"];
		let mut expected_stdout = expect["stdout"].as_str().unwrap().to_string();
		if name.starts_with("version") {
			expected_stdout = format!("{VERSION}\n");
		}
		let files: Vec<Value> = io.files.borrow().iter().map(|(path, content)| json!([path, content])).collect();
		let actual = json!({
			"code": code,
			"stdout": io.stdout.borrow().as_str(),
			"stderr": normalize_times(&io.stderr.borrow()),
			"files": files,
			"made": *io.made.borrow(),
			"requests": *io.transport.requests.lock().unwrap(),
		});
		let mut wanted = expect.clone();
		wanted["stdout"] = json!(expected_stdout);
		for key in ["code", "stdout", "stderr", "files", "made", "requests"] {
			if actual[key] != wanted[key] {
				failures.push(format!(
					"── {name} ({argv:?}): {key} differs\n   expected: {}\n   actual:   {}",
					shorten(&wanted[key]),
					shorten(&actual[key])
				));
			}
		}
	}
	assert!(
		failures.is_empty(),
		"{} of {} differences:\n{}",
		failures.len(),
		cases.as_array().unwrap().len(),
		failures.join("\n")
	);
}

fn shorten(value: &Value) -> String {
	let text = value.to_string();
	if text.chars().count() > 1500 { format!("{}…", text.chars().take(1500).collect::<String>()) } else { text }
}

fn outcome<T: Into<Value>>(result: Result<T, readtube::error::Error>) -> Value {
	match result {
		Ok(value) => value.into(),
		Err(error) => json!({ "error": error.code.as_str(), "message": error.message }),
	}
}

#[test]
fn functions_match_readtube_0_6() {
	let data = golden("functions.json");
	let mut failures = Vec::new();
	let mut check = |group: &str, input: &Value, expected: &Value, actual: Value| {
		if *expected != actual {
			failures.push(format!("── {group} {input}\n   expected: {expected}\n   actual:   {actual}"));
		}
	};

	for row in data["videoId"].as_array().unwrap() {
		check("videoId", &row[0], &row[1], outcome(parse_video_id(row[0].as_str().unwrap())));
	}
	for row in data["chapters"].as_array().unwrap() {
		let chapters = parse_chapters(row[0].as_str().unwrap(), row[1].as_f64());
		let actual = match chapters {
			Some(list) => Value::Array(list.iter().map(|c| json!({ "title": c.title, "start": c.start })).collect()),
			None => Value::Null,
		};
		check("chapters", &row[0], &normalize_numbers(&row[2]), normalize_numbers(&actual));
	}
	for row in data["fileName"].as_array().unwrap() {
		check("fileName", &row[0], &row[1], json!(file_name(row[0].as_str(), "jNQXAC9IVRw")));
	}
	for row in data["normalizeText"].as_array().unwrap() {
		check("normalizeText", &row[0], &row[1], json!(normalize_text(row[0].as_str().unwrap())));
	}
	for row in data["captionUrl"].as_array().unwrap() {
		check("captionUrl", &row[0], &row[1], outcome(caption_url(row[0].as_str().unwrap(), "jNQXAC9IVRw")));
	}
	for row in data["parseCaptions"].as_array().unwrap() {
		let actual = outcome(parse_captions(row[0].as_str().unwrap(), "jNQXAC9IVRw").map(|segments| {
			Value::Array(
				segments.iter().map(|s| json!({ "text": s.text, "start": s.start, "duration": s.duration })).collect(),
			)
		}));
		check("parseCaptions", &row[0], &normalize_numbers(&row[1]), normalize_numbers(&actual));
	}
	assert!(failures.is_empty(), "{} differences:\n{}", failures.len(), failures.join("\n"));
}

/// Numbers as f64, so 3 and 3.0 compare equal.
fn normalize_numbers(value: &Value) -> Value {
	match value {
		Value::Number(n) => json!(n.as_f64().unwrap()),
		Value::Array(items) => Value::Array(items.iter().map(normalize_numbers).collect()),
		Value::Object(map) => Value::Object(map.iter().map(|(k, v)| (k.clone(), normalize_numbers(v))).collect()),
		other => other.clone(),
	}
}
