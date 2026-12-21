//! The CLI without the process: argument handling, output, exit codes. Everything it needs from
//! its environment comes through [`CliIo`], so tests can run it whole.

use super::args::{self, Kind, OptionSpec};
use crate::error::{Error, ErrorCode};
use crate::formatters::{Format, format_transcript};
use crate::http::Transport;
use crate::js::{self, Json};
use crate::transcript::{Selection, get_transcript, get_video_metadata, list_transcripts};
use crate::types::{Track, Transcript, VideoMetadata};
use crate::youtube::client::RequestOptions;
use crate::youtube::config::{DEFAULT_TIMEOUT_MS, RETRY_DELAY_MS};
use crate::youtube::video_id::parse_video_id;
use std::cell::Cell;
use std::sync::atomic::AtomicBool;
use std::time::Instant;
use unicode_normalization::UnicodeNormalization;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Process exit codes.
pub mod exit {
	pub const OK: i32 = 0;
	pub const ERROR: i32 = 1;
	pub const USAGE: i32 = 2;
	pub const NOT_FOUND: i32 = 3;
	pub const BLOCKED: i32 = 4;
	pub const NETWORK: i32 = 5;
	pub const BAD_RESPONSE: i32 = 6;
	pub const ABORTED: i32 = 130;
}

fn exit_code(code: ErrorCode) -> i32 {
	match code {
		ErrorCode::InvalidVideoId => exit::USAGE,
		ErrorCode::VideoUnavailable
		| ErrorCode::TranscriptsDisabled
		| ErrorCode::TranscriptNotFound
		| ErrorCode::LanguageNotAvailable
		| ErrorCode::AgeRestricted => exit::NOT_FOUND,
		ErrorCode::ConsentRequired | ErrorCode::IpBlocked | ErrorCode::RateLimited | ErrorCode::PoTokenRequired => {
			exit::BLOCKED
		}
		ErrorCode::NetworkError | ErrorCode::Timeout => exit::NETWORK,
		ErrorCode::Aborted => exit::ABORTED,
		ErrorCode::InvalidResponse | ErrorCode::ApiChanged => exit::BAD_RESPONSE,
	}
}

/// Everything the CLI needs from its environment.
pub trait CliIo {
	fn stdout(&self, text: &str) -> Result<(), String>;
	fn stderr(&self, text: &str);
	/// All of standard input; empty when it is an interactive terminal.
	fn read_stdin(&self) -> Result<String, String>;
	fn write_file(&self, path: &str, content: &str) -> Result<(), String>;
	/// Whether the path is an existing directory.
	fn is_directory(&self, path: &str) -> Result<bool, String>;
	/// Creates the directory and its parents; does nothing when it exists.
	fn make_directory(&self, path: &str) -> Result<(), String>;
	fn transport(&self) -> &dyn Transport;
	/// Set when the user interrupts.
	fn abort(&self) -> Option<&AtomicBool> {
		None
	}
	/// Results from YouTube kept between runs; without it, nothing is cached.
	fn cache(&self) -> Option<&dyn Cache> {
		None
	}
	fn retry_delay_ms(&self) -> u64 {
		RETRY_DELAY_MS
	}
}

/// Stores strings by key. Any error is treated as a cache miss.
pub trait Cache {
	/// The value stored under the key, or `None` when there is none or it has expired.
	fn get(&self, key: &str) -> Result<Option<String>, String>;
	fn set(&self, key: &str, value: &str) -> Result<(), String>;
}

pub const HELP: &str = r#"readtube – YouTube transcript and subtitle downloader for humans and AI agents

Usage:
  readtube <url-or-id>... [options]
  echo <url-or-id> | readtube [options]

Output (plain text by default):
      --md, --markdown     Markdown with the title, video details and chapters
      --json               Complete structured data
      --srt, --vtt         Subtitles (one video per file)
  -t, --timestamps         Add timestamps to text and Markdown
  -o, --output <path>      Write to a file; .md, .json, .srt and .vtt pick the format
                           A directory (or a path ending in /) gets one file per
                           video, named after its title

Captions:
  -l, --lang <codes>       Preferred languages in order, comma-separated (e.g. cs,en)
  -g, --generated-only     Only use automatically generated captions

Instead of the transcript:
      --list               List the available caption tracks
      --metadata           Print the video details

Other:
      --timeout <seconds>  Give up after this many seconds (default: 30)
      --no-cache           Fetch from YouTube again instead of using a cached result
  -v, --verbose            Print diagnostics to standard error
  -h, --help               Show this help
  -V, --version            Show the version

Without --lang, the video's original language is used. Video IDs starting
with "-" can be passed after "--": readtube -- -abcdefghij

Several videos: pass several URLs or IDs, or one per line on standard input.
They are fetched one after another; text output puts "==> title (URL) <=="
before each video, Markdown separates them with "---", and JSON is an array.

Results are cached for 3 days in the user cache directory. READTUBE_CACHE_DIR
moves the cache, READTUBE_NO_CACHE=1 turns it off.

Exit codes:
  0 success                      4 blocked by YouTube (bot check, rate limit,
  1 unexpected error               PO token, consent)
  2 invalid usage or video ID    5 network error or timeout
  3 video, transcript or         6 unexpected response from YouTube
    language not available       130 interrupted
With several videos, the exit code is that of the first failed video, and the
others are still printed. A block (4) or an interrupt stops the remaining ones.

Examples:
  readtube https://youtu.be/jNQXAC9IVRw
  readtube jNQXAC9IVRw --lang cs,en --md
  readtube "URL" --json | jq '.segments | length'
  readtube "URL" --md | claude -p "Summarize this video"
  readtube "URL" -o subtitles.srt
  readtube "URL1" "URL2" --md -o ~/Downloads/
  readtube "URL1" "URL2" --md > videos.md
"#;

const OPTIONS: &[OptionSpec] = &[
	OptionSpec { name: "help", short: Some('h'), kind: Kind::Boolean },
	OptionSpec { name: "version", short: Some('V'), kind: Kind::Boolean },
	OptionSpec { name: "lang", short: Some('l'), kind: Kind::String },
	OptionSpec { name: "md", short: None, kind: Kind::Boolean },
	OptionSpec { name: "markdown", short: None, kind: Kind::Boolean },
	OptionSpec { name: "json", short: None, kind: Kind::Boolean },
	OptionSpec { name: "srt", short: None, kind: Kind::Boolean },
	OptionSpec { name: "vtt", short: None, kind: Kind::Boolean },
	OptionSpec { name: "timestamps", short: Some('t'), kind: Kind::Boolean },
	OptionSpec { name: "generated-only", short: Some('g'), kind: Kind::Boolean },
	OptionSpec { name: "list", short: None, kind: Kind::Boolean },
	OptionSpec { name: "metadata", short: None, kind: Kind::Boolean },
	OptionSpec { name: "output", short: Some('o'), kind: Kind::String },
	OptionSpec { name: "timeout", short: None, kind: Kind::String },
	OptionSpec { name: "no-cache", short: None, kind: Kind::Boolean },
	OptionSpec { name: "verbose", short: Some('v'), kind: Kind::Boolean },
];

/// The format options and the format each one selects.
const FORMAT_FLAGS: &[(&str, Format)] = &[
	("md", Format::Markdown),
	("markdown", Format::Markdown),
	("json", Format::Json),
	("srt", Format::Srt),
	("vtt", Format::Vtt),
];

const FORMAT_BY_EXTENSION: &[(&str, Format)] = &[
	("txt", Format::Text),
	("text", Format::Text),
	("md", Format::Markdown),
	("markdown", Format::Markdown),
	("json", Format::Json),
	("srt", Format::Srt),
	("vtt", Format::Vtt),
	("webvtt", Format::Vtt),
];

/// Options that earlier versions had, with what to do instead.
const REMOVED_OPTIONS: &[(&str, &str)] = &[
	("--format", "use --md, --json, --srt or --vtt"),
	("-f", "use --md, --json, --srt or --vtt"),
	("--no-header", "Markdown always has the video details, plain text has none"),
	("--no-chapters", "Markdown always has the chapter headings, plain text has none"),
	("--prefer-generated", "use -g, --generated-only for automatic captions"),
	("--translate", "YouTube refuses machine translations"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
	Transcript,
	List,
	Metadata,
}

impl Mode {
	fn name(self) -> &'static str {
		match self {
			Mode::Transcript => "transcript",
			Mode::List => "list",
			Mode::Metadata => "metadata",
		}
	}
}

/// What one video produced, by mode.
enum Value {
	Transcript(Box<Transcript>),
	List(Vec<Track>),
	Metadata(Box<VideoMetadata>),
}

struct Outcome {
	id: String,
	value: Value,
}

impl Value {
	fn to_json(&self) -> Json {
		match self {
			Value::Transcript(transcript) => transcript.to_json(),
			Value::List(tracks) => Json::Array(tracks.iter().map(Track::to_json).collect()),
			Value::Metadata(metadata) => metadata.to_json(),
		}
	}

	/// The video details; track lists have none.
	fn video(&self) -> Option<&VideoMetadata> {
		match self {
			Value::Transcript(transcript) => Some(&transcript.video),
			Value::Metadata(metadata) => Some(metadata),
			Value::List(_) => None,
		}
	}
}

enum Failure {
	Usage(String),
	Video(Error),
	Unexpected(String),
}

impl From<Error> for Failure {
	fn from(error: Error) -> Self {
		Failure::Video(error)
	}
}

/// Runs the CLI and returns the process exit code.
pub fn run(argv: &[String], io: &dyn CliIo) -> i32 {
	let verbose = Cell::new(false);
	match run_inner(argv, io, &verbose) {
		Ok(code) => code,
		Err(failure) => report(&failure, io, verbose.get(), None),
	}
}

fn run_inner(argv: &[String], io: &dyn CliIo, verbose: &Cell<bool>) -> Result<i32, Failure> {
	reject_removed_options(argv)?;
	let values = args::parse(&move_dash_ids_to_positionals(argv), OPTIONS).map_err(Failure::Usage)?;
	verbose.set(values.flag("verbose"));
	let stdout = |text: &str| io.stdout(text).map_err(Failure::Unexpected);

	if values.flag("help") {
		stdout(HELP)?;
		return Ok(exit::OK);
	}
	if values.flag("version") {
		stdout(&format!("{VERSION}\n"))?;
		return Ok(exit::OK);
	}
	if values.flag("list") && values.flag("metadata") {
		return Err(Failure::Usage("Use either --list or --metadata, not both.".into()));
	}

	let inputs = if values.positionals.is_empty() { read_inputs(io)? } else { values.positionals.clone() };
	let output = values.value("output");
	let directory = output_directory(output, io);
	let format = resolve_format(&values, if directory.is_none() { output } else { None })?;
	let timeout_ms = parse_timeout(values.value("timeout"))?;
	let mode = if values.flag("list") {
		Mode::List
	} else if values.flag("metadata") {
		Mode::Metadata
	} else {
		Mode::Transcript
	};
	// Their files would take the names of the transcripts and replace them.
	if directory.is_some() && mode != Mode::Transcript {
		return Err(Failure::Usage(format!("--{} takes a file for --output, not a directory.", mode.name())));
	}
	let mut ids: Vec<String> = Vec::new();
	for input in &inputs {
		let id = parse_video_id(input)?;
		if !ids.contains(&id) {
			ids.push(id);
		}
	}
	let single = ids.len() == 1;
	if !single && mode == Mode::Transcript && matches!(format, Format::Srt | Format::Vtt) && directory.is_none() {
		let name = if format == Format::Srt { "srt" } else { "vtt" };
		return Err(Failure::Usage(format!("--{name} takes one video at a time, or give --output a directory.")));
	}

	let log = |message: &str| io.stderr(&format!("readtube: {message}\n"));
	let debug: Option<&dyn Fn(&str)> = if verbose.get() { Some(&log) } else { None };
	let mut request = RequestOptions::new(io.transport());
	request.timeout_ms = timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS);
	request.abort = io.abort();
	request.log = debug;
	request.retry_delay_ms = io.retry_delay_ms();

	let selection = Selection {
		languages: values
			.all("lang")
			.iter()
			.flat_map(|value| value.split(','))
			.map(|code| js::trim(code).to_string())
			.filter(|code| !code.is_empty())
			.collect(),
		generated_only: values.flag("generated-only"),
	};
	let cache = io.cache().map(|store| CacheUse { store, read: !values.flag("no-cache") });

	let load = |id: &str| -> Result<Value, Error> {
		let label = if single { String::new() } else { format!("{id}: ") };
		let mut key = vec![
			("version".to_string(), Json::str(VERSION)),
			("mode".to_string(), Json::str(mode.name())),
			("id".to_string(), Json::str(id)),
		];
		match mode {
			Mode::List => cached(
				cache.as_ref(),
				debug,
				&label,
				key,
				|v| Track::list_from_json(v).map(Value::List),
				|| list_transcripts(id, request).map(Value::List),
			),
			Mode::Metadata => cached(
				cache.as_ref(),
				debug,
				&label,
				key,
				|v| VideoMetadata::from_json(v).map(|m| Value::Metadata(Box::new(m))),
				|| get_video_metadata(id, request).map(|m| Value::Metadata(Box::new(m))),
			),
			Mode::Transcript => {
				if !selection.languages.is_empty() {
					key.push((
						"languages".to_string(),
						Json::Array(selection.languages.iter().map(|code| Json::str(code)).collect()),
					));
				}
				if selection.generated_only {
					key.push(("generatedOnly".to_string(), Json::Bool(true)));
				}
				let started = Instant::now();
				let value = cached(
					cache.as_ref(),
					debug,
					&label,
					key,
					|v| Transcript::from_json(v).map(|t| Value::Transcript(Box::new(t))),
					|| get_transcript(id, request, &selection).map(|t| Value::Transcript(Box::new(t))),
				)?;
				if let (Some(debug), Value::Transcript(transcript)) = (debug, &value) {
					debug(&format!(
						"{label}selected {} ({}), {} segments in {} ms",
						transcript.language_code,
						if transcript.is_generated { "auto-generated" } else { "manual" },
						transcript.segments.len(),
						started.elapsed().as_millis()
					));
				}
				Ok(value)
			}
		}
	};

	let mut results: Vec<Outcome> = Vec::new();
	let mut code = exit::OK;
	for (index, id) in ids.iter().enumerate() {
		match load(id) {
			Ok(value) => results.push(Outcome { id: id.clone(), value }),
			Err(error) => {
				// One video keeps the plain error message; with several, each failure names its video.
				if single {
					return Err(Failure::Video(error));
				}
				let failed = report(&Failure::Video(error), io, verbose.get(), Some(id));
				if code == exit::OK {
					code = failed;
				}
				let remaining = ids.len() - index - 1;
				if (failed == exit::BLOCKED || failed == exit::ABORTED) && remaining > 0 {
					let videos = if remaining == 1 { "video was" } else { "videos were" };
					io.stderr(&format!("readtube: stopped; {remaining} more {videos} not requested.\n"));
					break;
				}
			}
		}
	}
	if results.is_empty() {
		return Ok(code);
	}

	let timestamps = values.flag("timestamps");
	if let Some(directory) = directory {
		io.make_directory(&directory).map_err(Failure::Unexpected)?;
		let mut used: Vec<String> = Vec::new();
		for result in &results {
			let name = file_name(result.value.video().and_then(|video| video.title.as_deref()), &result.id);
			let path = join_path(&directory, &unique_name(&name, format, &mut used));
			let content = with_newline(render(std::slice::from_ref(result), format, true, timestamps));
			io.write_file(&path, &content).map_err(Failure::Unexpected)?;
			if let Some(debug) = debug {
				debug(&format!("wrote {path}"));
			}
			stdout(&format!("{path}\n"))?;
		}
		return Ok(code);
	}
	let content = with_newline(render(&results, format, single, timestamps));
	match output {
		Some(path) => {
			io.write_file(path, &content).map_err(Failure::Unexpected)?;
			if let Some(debug) = debug {
				debug(&format!("wrote {path}"));
			}
		}
		None => stdout(&content)?,
	}
	Ok(code)
}

struct CacheUse<'a> {
	store: &'a dyn Cache,
	read: bool,
}

/// Returns the cached result for the key, or fetches it and caches it. The key includes the
/// version, because the shape of a result may change between releases. Cache errors are misses.
fn cached(
	cache: Option<&CacheUse>,
	debug: Option<&dyn Fn(&str)>,
	label: &str,
	key: Vec<(String, Json)>,
	parse: impl Fn(&serde_json::Value) -> Option<Value>,
	fetch: impl FnOnce() -> Result<Value, Error>,
) -> Result<Value, Error> {
	let key = Json::Object(key).compact();
	let log = |message: String| {
		if let Some(debug) = debug {
			debug(&message);
		}
	};
	if let Some(cache) = cache.filter(|cache| cache.read) {
		let hit = cache.store.get(&key).and_then(|hit| match hit {
			None => Ok(None),
			Some(text) => {
				let value: serde_json::Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
				parse(&value).map(Some).ok_or_else(|| "unexpected entry".to_string())
			}
		});
		match hit {
			Ok(Some(value)) => {
				log(format!("{label}from the cache"));
				return Ok(value);
			}
			Ok(None) => {}
			Err(error) => log(format!("{label}cache read failed: {error}")),
		}
	}
	let value = fetch()?;
	if let Some(cache) = cache
		&& let Err(error) = cache.store.set(&key, &value.to_json().compact())
	{
		log(format!("{label}cache write failed: {error}"));
	}
	Ok(value)
}

impl Track {
	fn list_from_json(value: &serde_json::Value) -> Option<Vec<Track>> {
		value.as_array()?.iter().map(Track::from_json).collect()
	}
}

/// One video's output as before; several are separated, and JSON becomes an array.
fn render(results: &[Outcome], format: Format, single: bool, timestamps: bool) -> String {
	if format == Format::Json {
		let values: Vec<Json> = results.iter().map(|result| result.value.to_json()).collect();
		return if single {
			values.into_iter().next().unwrap_or(Json::Null).pretty()
		} else {
			Json::Array(values).pretty()
		};
	}
	let blocks: Vec<String> = results
		.iter()
		.map(|result| match &result.value {
			Value::List(tracks) => format_tracks(tracks),
			Value::Metadata(metadata) => format_metadata(metadata, format),
			Value::Transcript(transcript) => format_transcript(transcript, format, timestamps),
		})
		.collect();
	if single {
		return blocks.into_iter().next().unwrap_or_default();
	}
	if format == Format::Markdown {
		return blocks.iter().map(|block| js::trim_end(block)).collect::<Vec<_>>().join("\n\n---\n\n");
	}
	results
		.iter()
		.zip(&blocks)
		.map(|(result, block)| format!("==> {} <==\n{}", heading(result), js::trim_end(block)))
		.collect::<Vec<_>>()
		.join("\n\n")
}

fn with_newline(output: String) -> String {
	if output.is_empty() || output.ends_with('\n') { output } else { output + "\n" }
}

fn heading(result: &Outcome) -> String {
	let video = result.value.video();
	let url = video.map_or_else(|| format!("https://www.youtube.com/watch?v={}", result.id), |video| video.url.clone());
	match video.and_then(|video| video.title.as_deref()) {
		Some(title) => format!("{title} ({url})"),
		None => url,
	}
}

fn report(failure: &Failure, io: &dyn CliIo, verbose: bool, video_id: Option<&str>) -> i32 {
	let prefix = video_id.map(|id| format!("{id}: ")).unwrap_or_default();
	match failure {
		Failure::Video(error) => {
			io.stderr(&format!("readtube: {prefix}{} [{}]\n", error.message, error.code));
			if verbose && let Some(cause) = &error.cause {
				io.stderr(&format!("readtube: cause: {cause}\n"));
			}
			exit_code(error.code)
		}
		Failure::Usage(message) => {
			io.stderr(&format!("readtube: {message}\nRun \"readtube --help\" for usage.\n"));
			exit::USAGE
		}
		Failure::Unexpected(message) => {
			io.stderr(&format!("readtube: {prefix}unexpected error: {message}\n"));
			exit::ERROR
		}
	}
}

/// Every non-empty line of standard input is a video.
fn read_inputs(io: &dyn CliIo) -> Result<Vec<String>, Failure> {
	let text = io.read_stdin().map_err(Failure::Unexpected)?;
	let lines: Vec<String> = crate::youtube::chapters::split_lines(&text)
		.into_iter()
		.map(|line| js::trim(line).to_string())
		.filter(|line| !line.is_empty())
		.collect();
	if lines.is_empty() {
		return Err(Failure::Usage("No video URL or ID given.".into()));
	}
	Ok(lines)
}

/// The directory --output names: a path ending in a slash (created when missing) or an existing
/// directory. Anything else, also when it cannot be checked, is a file.
fn output_directory(output: Option<&str>, io: &dyn CliIo) -> Option<String> {
	let output = output.filter(|output| !output.is_empty())?;
	if output.ends_with(['/', '\\']) {
		return Some(output.to_string());
	}
	io.is_directory(output).ok().filter(|is| *is).map(|_| output.to_string())
}

/// Room for " (2)" and the extension within the 255 bytes most file systems allow.
const MAX_NAME_BYTES: usize = 200;

/// A file name (without extension) from a video title that is safe on every platform: no path
/// separators or characters Windows and macOS refuse, no control or bidirectional characters, no
/// leading dots (hidden files, "..") and no trailing dots or spaces. Falls back to the video ID
/// when the video has no title or nothing usable is left of it.
pub fn file_name(title: Option<&str>, id: &str) -> String {
	let normalized: String = title.unwrap_or("").nfc().collect();
	let mut replaced = String::with_capacity(normalized.len());
	let mut in_run = false;
	for c in normalized.chars() {
		if is_unsafe_in_name(c) {
			if !in_run {
				replaced.push(' ');
				in_run = true;
			}
		} else {
			replaced.push(c);
			in_run = false;
		}
	}
	let collapsed = js::collapse_spaces(&replaced);
	let cleaned = collapsed.trim_start_matches(|c: char| js::is_space(c) || c == '.');
	let mut truncated = String::new();
	for c in cleaned.chars() {
		if truncated.len() + c.len_utf8() > MAX_NAME_BYTES {
			break;
		}
		truncated.push(c);
	}
	let name = truncated.trim_end_matches(|c: char| js::is_space(c) || c == '.');
	if name.is_empty() || is_reserved_name(name) { id.to_string() } else { name.to_string() }
}

/// `[\p{Cc}\u200e\u200f\u202a-\u202e\u2066-\u2069/\\:*?"<>|]`
fn is_unsafe_in_name(c: char) -> bool {
	c.is_control()
		|| matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
		|| "/\\:*?\"<>|".contains(c)
}

/// Names Windows reserves for devices, also with an extension:
/// `/^(con|prn|aux|nul|com[0-9¹²³]|lpt[0-9¹²³])(\..*)?$/i`.
fn is_reserved_name(name: &str) -> bool {
	let (stem, extension) = match name.find('.') {
		Some(dot) => (&name[..dot], Some(&name[dot..])),
		None => (name, None),
	};
	if extension.is_some_and(|ext| ext.chars().any(js::is_line_terminator)) {
		return false;
	}
	let lower = stem.to_ascii_lowercase();
	if ["con", "prn", "aux", "nul"].contains(&lower.as_str()) {
		return true;
	}
	let mut chars = lower.chars();
	let prefix: String = chars.by_ref().take(3).collect();
	let rest: Vec<char> = chars.collect();
	(prefix == "com" || prefix == "lpt") && rest.len() == 1 && (rest[0].is_ascii_digit() || "¹²³".contains(rest[0]))
}

/// The name with the format's extension and, when an earlier video of this run took it, a
/// number: "Title (2).md". Names are compared ignoring case, as macOS and Windows do.
fn unique_name(name: &str, format: Format, used: &mut Vec<String>) -> String {
	let extension = format.extension();
	let mut number = 1;
	loop {
		let candidate =
			if number == 1 { format!("{name}.{extension}") } else { format!("{name} ({number}).{extension}") };
		let key = candidate.to_lowercase();
		if !used.contains(&key) {
			used.push(key);
			return candidate;
		}
		number += 1;
	}
}

fn join_path(directory: &str, name: &str) -> String {
	if directory.ends_with(['/', '\\']) { format!("{directory}{name}") } else { format!("{directory}/{name}") }
}

/// A format option wins over the extension of --output; plain text is the default.
fn resolve_format(values: &args::Parsed, output: Option<&str>) -> Result<Format, Failure> {
	let mut chosen: Vec<Format> = Vec::new();
	for (flag, format) in FORMAT_FLAGS {
		if values.flag(flag) && !chosen.contains(format) {
			chosen.push(*format);
		}
	}
	if chosen.len() > 1 {
		return Err(Failure::Usage("Use only one of --md, --json, --srt and --vtt.".into()));
	}
	if let Some(format) = chosen.first() {
		return Ok(*format);
	}
	let extension = output.and_then(|output| {
		let (_, extension) = output.rsplit_once('.')?;
		(!extension.is_empty() && extension.bytes().all(|b| b.is_ascii_alphanumeric()))
			.then(|| extension.to_ascii_lowercase())
	});
	Ok(extension
		.and_then(|extension| FORMAT_BY_EXTENSION.iter().find(|(ext, _)| *ext == extension).map(|(_, format)| *format))
		.unwrap_or(Format::Text))
}

/// Options of earlier versions fail with a hint instead of a bare "Unknown option".
fn reject_removed_options(argv: &[String]) -> Result<(), Failure> {
	for token in argv {
		if token == "--" {
			return Ok(());
		}
		let name = token.split('=').next().unwrap_or(token);
		if let Some((_, hint)) = REMOVED_OPTIONS.iter().find(|(option, _)| *option == name) {
			return Err(Failure::Usage(format!("{name} was removed: {hint}.")));
		}
	}
	Ok(())
}

fn parse_timeout(value: Option<&str>) -> Result<Option<u64>, Failure> {
	let Some(value) = value else { return Ok(None) };
	let seconds = js::number(value);
	if !seconds.is_finite() || seconds <= 0.0 {
		return Err(Failure::Usage(format!("Invalid --timeout \"{value}\". Give a number of seconds.")));
	}
	Ok(Some(js::round(seconds * 1000.0) as u64))
}

/// Video IDs may start with "-", which would be read as an option. Tokens that look like such
/// an ID are passed as positionals.
fn move_dash_ids_to_positionals(argv: &[String]) -> Vec<String> {
	let separator = argv.iter().position(|token| token == "--");
	let (head, tail) = match separator {
		Some(index) => (&argv[..index], &argv[index + 1..]),
		None => (argv, &argv[argv.len()..]),
	};
	let is_dash_id = |token: &String| {
		let bytes = token.as_bytes();
		bytes.len() == 11
			&& bytes[0] == b'-'
			&& (bytes[1].is_ascii_alphanumeric() || bytes[1] == b'_')
			&& bytes[2..].iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-')
	};
	let ids: Vec<String> = head.iter().filter(|token| is_dash_id(token)).cloned().collect();
	if ids.is_empty() {
		return argv.to_vec();
	}
	let mut moved: Vec<String> = head.iter().filter(|token| !is_dash_id(token)).cloned().collect();
	moved.push("--".to_string());
	moved.extend(ids);
	moved.extend(tail.iter().cloned());
	moved
}

fn format_tracks(tracks: &[Track]) -> String {
	if tracks.is_empty() {
		return "No captions available.".to_string();
	}
	let code_width = tracks.iter().map(|t| js::utf16_len(&t.language_code)).max().unwrap_or(0);
	let name_width = tracks.iter().map(|t| js::utf16_len(&t.language)).max().unwrap_or(0);
	tracks
		.iter()
		.map(|track| {
			[
				js::pad_end(&track.language_code, code_width),
				js::pad_end(&track.language, name_width),
				(if track.is_generated { "auto-generated" } else { "manual" }).to_string(),
			]
			.join("  ")
		})
		.collect::<Vec<_>>()
		.join("\n")
}

fn format_metadata(metadata: &VideoMetadata, format: Format) -> String {
	let duration = metadata.duration.map(clock);
	if format == Format::Markdown {
		let mut lines = vec![
			format!("# {}", metadata.title.as_deref().unwrap_or(&metadata.id)),
			String::new(),
			format!("- Source: {}", metadata.url),
		];
		if let Some(author) = &metadata.author {
			lines.push(format!("- Author: {author}"));
		}
		if let Some(channel_id) = &metadata.channel_id {
			lines.push(format!("- Channel ID: {channel_id}"));
		}
		if let Some(duration) = &duration {
			lines.push(format!("- Duration: {duration}"));
		}
		if let Some(thumbnail) = &metadata.thumbnail {
			lines.push(format!("- Thumbnail: {thumbnail}"));
		}
		if let Some(chapters) = &metadata.chapters {
			lines.extend([String::new(), "## Chapters".to_string(), String::new()]);
			for chapter in chapters {
				lines.push(format!(
					"- [{}]({}&t={}s) {}",
					clock(chapter.start),
					metadata.url,
					js::format_number(chapter.start),
					chapter.title
				));
			}
		}
		if let Some(description) = &metadata.description {
			lines.extend([String::new(), "## Description".to_string(), String::new(), description.clone()]);
		}
		return lines.join("\n");
	}
	let fields: [(&str, Option<&str>); 7] = [
		("ID", Some(&metadata.id)),
		("URL", Some(&metadata.url)),
		("Title", metadata.title.as_deref()),
		("Author", metadata.author.as_deref()),
		("Channel ID", metadata.channel_id.as_deref()),
		("Duration", duration.as_deref()),
		("Thumbnail", metadata.thumbnail.as_deref()),
	];
	let mut lines: Vec<String> =
		fields.iter().filter_map(|(name, value)| value.map(|value| format!("{name}: {value}"))).collect();
	if let Some(chapters) = &metadata.chapters {
		lines.extend([String::new(), "Chapters:".to_string()]);
		for chapter in chapters {
			lines.push(format!("{} {}", clock(chapter.start), chapter.title));
		}
	}
	if let Some(description) = &metadata.description {
		lines.extend([String::new(), description.clone()]);
	}
	lines.join("\n")
}

fn clock(seconds: f64) -> String {
	let h = (seconds / 3600.0).floor();
	let m = ((seconds % 3600.0) / 60.0).floor();
	let s = (seconds % 60.0).floor();
	let minutes = if h > 0.0 { format!("{:0>2}", js::format_number(m)) } else { js::format_number(m) };
	let hours = if h > 0.0 { format!("{}:", js::format_number(h)) } else { String::new() };
	format!("{hours}{minutes}:{:0>2}", js::format_number(s))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn file_names() {
		assert_eq!(file_name(Some("Me at the zoo"), "id"), "Me at the zoo");
		assert_eq!(file_name(Some("AC/DC: Live? <2024> | \"Best\""), "id"), "AC DC Live 2024 Best");
		assert_eq!(file_name(Some("../../etc/passwd"), "id"), "etc passwd");
		assert_eq!(file_name(Some("nul.txt"), "id"), "id");
		assert_eq!(file_name(Some("com¹"), "id"), "id");
		assert_eq!(file_name(Some("Console"), "id"), "Console");
		assert_eq!(file_name(None, "id"), "id");
		assert_eq!(file_name(Some(&"ž".repeat(150)), "id"), "ž".repeat(100));
	}

	#[test]
	fn metadata_clock() {
		assert_eq!(clock(19.0), "0:19");
		assert_eq!(clock(3725.0), "1:02:05");
		assert_eq!(clock(19.5), "0:19");
	}
}
