use super::client::{po_token_error, text_of};
use super::config::{CAPTION_FORMAT, PO_TOKEN_PARAM, TIMEDTEXT_PATH, YOUTUBE_ORIGIN};
use super::url::Url;
use crate::error::{Error, ErrorCode, Result};
use crate::js;
use crate::types::{Segment, Track};
use serde_json::Value;

/// A caption track including its (signed, short-lived) download URL.
#[derive(Debug, Clone, PartialEq)]
pub struct CaptionTrack {
	pub track: Track,
	pub base_url: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CaptionInfo {
	pub tracks: Vec<CaptionTrack>,
	/// Index of the track YouTube would show by default. It follows the interface language
	/// (`hl`), so it says nothing about the language of the video.
	pub default_track_index: Option<f64>,
	/// Language of the original audio, for videos with several audio tracks (dubbing).
	pub audio_language: Option<String>,
}

/// Extracts caption tracks from a player response. Returns no tracks when captions are off.
pub fn extract_captions(player: &Value, video_id: &str) -> Result<CaptionInfo> {
	let renderer = player.get("captions").and_then(|c| c.get("playerCaptionsTracklistRenderer"));
	let Some(renderer) = renderer.filter(|r| r.is_object()) else {
		return Ok(CaptionInfo::default());
	};
	let Some(caption_tracks) = renderer.get("captionTracks").and_then(Value::as_array) else {
		return Ok(CaptionInfo::default());
	};

	let translation_codes: Vec<String> = renderer
		.get("translationLanguages")
		.and_then(Value::as_array)
		.map(|languages| {
			languages
				.iter()
				.filter(|item| item.is_object())
				.filter_map(|item| item.get("languageCode").and_then(Value::as_str).map(str::to_string))
				.collect()
		})
		.unwrap_or_default();

	let mut tracks = Vec::with_capacity(caption_tracks.len());
	for item in caption_tracks {
		let base_url = item.get("baseUrl").and_then(Value::as_str).filter(|_| item.is_object());
		let language_code = item.get("languageCode").and_then(Value::as_str);
		let (Some(base_url), Some(language_code)) = (base_url, language_code) else {
			return Err(Error::new(
				ErrorCode::ApiChanged,
				"A caption track in the player response has an unexpected structure.",
			)
			.video(video_id));
		};
		let is_translatable = item.get("isTranslatable") == Some(&Value::Bool(true));
		let name = clean_track_name(&text_of(item.get("name")));
		tracks.push(CaptionTrack {
			track: Track {
				language: if name.is_empty() { language_code.to_string() } else { name },
				language_code: language_code.to_string(),
				is_generated: item.get("kind").and_then(Value::as_str) == Some("asr"),
				is_translatable,
				translation_languages: if is_translatable { translation_codes.clone() } else { Vec::new() },
			},
			base_url: base_url.to_string(),
		});
	}

	let audio_tracks: &[Value] = renderer.get("audioTracks").and_then(Value::as_array).map_or(&[], Vec::as_slice);
	let audio_index = renderer.get("defaultAudioTrackIndex").and_then(Value::as_f64).unwrap_or(0.0);
	let audio_track = array_index(audio_tracks, audio_index).filter(|track| track.is_object());
	let default_track_index =
		audio_track.and_then(|track| track.get("defaultCaptionTrackIndex")).and_then(Value::as_f64);
	let audio_language = original_audio_language(player.get("streamingData"))
		.or_else(|| audio_track.and_then(|track| audio_track_language(track.get("audioTrackId"))));
	Ok(CaptionInfo { tracks, default_track_index, audio_language })
}

/// `array[index]` with a JavaScript number as the index.
pub fn array_index<T>(items: &[T], index: f64) -> Option<&T> {
	if index >= 0.0 && index.fract() == 0.0 && index < items.len() as f64 { items.get(index as usize) } else { None }
}

/// The video's original (spoken) language, or `None` when YouTube gives no reliable hint.
///
/// 1. Videos with several audio tracks (dubbing): the original audio track.
/// 2. Otherwise the language of the automatic captions, which YouTube generates from the
///    audio. Auto-dubbed videos have automatic captions for every dub, so this only counts
///    when there is exactly one automatic track.
/// 3. A video with a single caption track.
pub fn original_language(info: &CaptionInfo) -> Option<String> {
	if let Some(language) = &info.audio_language {
		return Some(language.clone());
	}
	let generated: Vec<&CaptionTrack> = info.tracks.iter().filter(|t| t.track.is_generated).collect();
	if generated.len() == 1 {
		return Some(generated[0].track.language_code.clone());
	}
	if info.tracks.len() == 1 { Some(info.tracks[0].track.language_code.clone()) } else { None }
}

/// Finds the original audio track among the streaming formats: auto-dubbed tracks are flagged
/// with `isAutoDubbed`. (`audioIsDefault` follows the interface language, so it would point to
/// a dub.)
fn original_audio_language(streaming_data: Option<&Value>) -> Option<String> {
	let formats = streaming_data.filter(|d| d.is_object())?.get("adaptiveFormats")?.as_array()?;
	let mut originals: Vec<&str> = Vec::new();
	for format in formats {
		let Some(track) = format.get("audioTrack").filter(|t| t.is_object()) else { continue };
		if let Some(id) = track.get("id").and_then(Value::as_str)
			&& track.get("isAutoDubbed") != Some(&Value::Bool(true))
			&& !originals.contains(&id)
		{
			originals.push(id);
		}
	}
	if originals.len() == 1 { audio_track_language(Some(&Value::from(originals[0]))) } else { None }
}

/// Audio track IDs look like "en-US.4": a language code and a variant number.
fn audio_track_language(id: Option<&Value>) -> Option<String> {
	let id = id?.as_str()?;
	let language = id.split('.').next().unwrap_or("");
	// /^[a-z]{2,3}(-[A-Za-z0-9]{2,8})*$/i
	let mut parts = language.split('-');
	let primary = parts.next()?;
	let valid = (2..=3).contains(&primary.len())
		&& primary.bytes().all(|b| b.is_ascii_alphabetic())
		&& parts.all(|part| (2..=8).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric()));
	valid.then(|| language.to_string())
}

/// Builds the download URL for a track. The URL comes from YouTube's response, so it is only
/// accepted when it points to YouTube's timed text endpoint.
pub fn caption_url(base_url: &str, video_id: &str) -> Result<String> {
	let origin = Url::parse(YOUTUBE_ORIGIN, None).expect("valid origin");
	let Some(mut url) = Url::parse(base_url, Some(&origin)) else {
		return Err(Error::new(ErrorCode::ApiChanged, "A caption track has an invalid URL.")
			.video(video_id)
			.cause(format!("Invalid URL: {base_url}")));
	};
	if url.origin() != YOUTUBE_ORIGIN || url.path != TIMEDTEXT_PATH {
		return Err(Error::new(
			ErrorCode::ApiChanged,
			format!("A caption track points to an unexpected location ({}{}).", url.origin(), url.path),
		)
		.video(video_id));
	}
	if url.query_param(PO_TOKEN_PARAM.0).as_deref() == Some(PO_TOKEN_PARAM.1) {
		return Err(po_token_error(video_id));
	}
	url.set_query_param("fmt", CAPTION_FORMAT);
	Ok(url.href())
}

/// Parses caption data in YouTube's JSON (`json3`) or XML (`srv1`, `srv3`) format into
/// normalized segments.
pub fn parse_captions(body: &str, video_id: &str) -> Result<Vec<Segment>> {
	let data = js::trim(body);
	if data.starts_with('{') {
		return Ok(normalize_segments(parse_json3(data, video_id)?));
	}
	if data.starts_with('<') {
		return Ok(normalize_segments(parse_xml(data)));
	}
	Err(Error::new(ErrorCode::InvalidResponse, "The caption data is neither JSON nor XML.").video(video_id))
}

fn parse_json3(data: &str, video_id: &str) -> Result<Vec<Segment>> {
	let json: Value = serde_json::from_str(data).map_err(|cause| {
		Error::new(ErrorCode::InvalidResponse, "The caption data is not valid JSON.")
			.video(video_id)
			.cause(cause.to_string())
	})?;
	let Some(object) = json.as_object() else {
		return Err(
			Error::new(ErrorCode::InvalidResponse, "The caption data has an unexpected structure.").video(video_id)
		);
	};
	let Some(events) = object.get("events").and_then(Value::as_array) else {
		if object.contains_key("wireMagic") {
			return Ok(Vec::new());
		}
		return Err(Error::new(ErrorCode::InvalidResponse, "The caption data has no events.").video(video_id));
	};

	let mut segments = Vec::new();
	for event in events {
		let Some(segs) = event.get("segs").and_then(Value::as_array).filter(|_| event.is_object()) else {
			continue;
		};
		let text: String = segs.iter().filter_map(|seg| seg.get("utf8").and_then(Value::as_str)).collect();
		segments.push(Segment {
			text,
			start: to_number(event.get("tStartMs")) / 1000.0,
			duration: to_number(event.get("dDurationMs")) / 1000.0,
		});
	}
	Ok(segments)
}

/// Parses `<text start="s" dur="s">` (srv1) and `<p t="ms" d="ms">` (srv3) captions.
fn parse_xml(data: &str) -> Vec<Segment> {
	let segments: Vec<Segment> = xml_elements(data, "text")
		.into_iter()
		.map(|(attributes, content)| {
			let attributes = parse_attributes(attributes);
			Segment {
				text: decode_entities(&strip_tags(content.unwrap_or(""))),
				start: attribute_number(&attributes, "start"),
				duration: attribute_number(&attributes, "dur"),
			}
		})
		.collect();
	if !segments.is_empty() {
		return segments;
	}
	xml_elements(data, "p")
		.into_iter()
		.map(|(attributes, content)| {
			let attributes = parse_attributes(attributes);
			Segment {
				text: decode_entities(&strip_tags(content.unwrap_or(""))),
				start: attribute_number(&attributes, "t") / 1000.0,
				duration: attribute_number(&attributes, "d") / 1000.0,
			}
		})
		.collect()
}

/// All matches of `/<NAME\b([^>]*?)(?:\/>|>([\s\S]*?)<\/NAME>)/g`: the attributes and, unless
/// the element is self-closing, its content.
fn xml_elements<'a>(data: &'a str, name: &str) -> Vec<(&'a str, Option<&'a str>)> {
	let open = format!("<{name}");
	let close = format!("</{name}>");
	let mut found = Vec::new();
	let mut from = 0;
	'search: while let Some(offset) = data[from..].find(&open) {
		let start = from + offset;
		let after_name = start + open.len();
		let boundary = data[after_name..].chars().next().is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
		if !boundary {
			from = start + 1;
			continue;
		}
		// [^>]*? grows one character at a time; at each length "/>" is tried before ">".
		let rest = &data[after_name..];
		let mut attributes_end = 0;
		loop {
			let tail = &rest[attributes_end..];
			if tail.starts_with("/>") {
				found.push((&rest[..attributes_end], None));
				from = after_name + attributes_end + 2;
				continue 'search;
			}
			if let Some(content) = tail.strip_prefix('>') {
				if let Some(end) = content.find(&close) {
					found.push((&rest[..attributes_end], Some(&content[..end])));
					from = after_name + attributes_end + 1 + end + close.len();
					continue 'search;
				}
				break;
			}
			match tail.chars().next() {
				Some(c) => attributes_end += c.len_utf8(),
				None => break,
			}
		}
		from = start + 1;
	}
	found
}

/// Attributes matched by `/([a-zA-Z_:][\w:.-]*)\s*=\s*"([^"]*)"/g`; a later duplicate wins.
fn parse_attributes(source: &str) -> Vec<(String, String)> {
	let chars: Vec<char> = source.chars().collect();
	let is_name_start = |c: char| c.is_ascii_alphabetic() || c == '_' || c == ':';
	let is_name = |c: char| c.is_ascii_alphanumeric() || "_:.-".contains(c);
	let mut attributes: Vec<(String, String)> = Vec::new();
	let mut i = 0;
	while i < chars.len() {
		if !is_name_start(chars[i]) {
			i += 1;
			continue;
		}
		let name_start = i;
		let mut j = i + 1;
		while j < chars.len() && is_name(chars[j]) {
			j += 1;
		}
		let name: String = chars[name_start..j].iter().collect();
		let mut k = j;
		while k < chars.len() && js::is_space(chars[k]) {
			k += 1;
		}
		if chars.get(k) == Some(&'=') {
			k += 1;
			while k < chars.len() && js::is_space(chars[k]) {
				k += 1;
			}
			if chars.get(k) == Some(&'"')
				&& let Some(len) = chars[k + 1..].iter().position(|&c| c == '"')
			{
				let value: String = chars[k + 1..k + 1 + len].iter().collect();
				attributes.retain(|(key, _)| *key != name);
				attributes.push((name, value));
				i = k + 1 + len + 1;
				continue;
			}
		}
		i += 1;
	}
	attributes
}

fn attribute_number(attributes: &[(String, String)], name: &str) -> f64 {
	let value = attributes.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str());
	match value {
		Some(value) => finite_or_zero(js::number(value)),
		None => 0.0,
	}
}

/// `Number(value)` for numbers and strings; anything else, or a non-finite result, is 0.
fn to_number(value: Option<&Value>) -> f64 {
	let number = match value {
		Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
		Some(Value::String(s)) => js::number(s),
		Some(Value::Bool(b)) => f64::from(u8::from(*b)),
		Some(Value::Null) => 0.0,
		Some(Value::Array(items)) => match items.as_slice() {
			[] => 0.0,
			[single] => match single {
				Value::Array(_) | Value::Object(_) => f64::NAN,
				Value::String(s) => js::number(s),
				Value::Number(n) => n.as_f64().unwrap_or(0.0),
				Value::Bool(b) => js::number(&b.to_string()),
				Value::Null => 0.0,
			},
			_ => f64::NAN,
		},
		Some(Value::Object(_)) | None => f64::NAN,
	};
	finite_or_zero(number)
}

fn finite_or_zero(number: f64) -> f64 {
	if number.is_finite() { number } else { 0.0 }
}

/// Normalizes text, drops empty segments and removes duplicated cues.
///
/// A cue is treated as a duplicate only when it repeats the previous text and starts at the
/// same time (animated captions repeat cues like that). Identical text at a later time is
/// kept, even when the cues overlap: automatic captions overlap all the time, and people do
/// repeat themselves.
pub fn normalize_segments(segments: Vec<Segment>) -> Vec<Segment> {
	let mut result: Vec<Segment> = Vec::with_capacity(segments.len());
	for segment in segments {
		let text = normalize_text(&segment.text);
		if text.is_empty() {
			continue;
		}
		let start = round_ms(js::non_negative(segment.start));
		let duration = round_ms(js::non_negative(segment.duration));
		if let Some(previous) = result.last_mut()
			&& previous.text == text
			&& (start - previous.start).abs() < 0.001
		{
			previous.duration = previous.duration.max(duration);
			continue;
		}
		result.push(Segment { text, start, duration });
	}
	result
}

fn round_ms(seconds: f64) -> f64 {
	js::round(seconds * 1000.0) / 1000.0
}

/// Decodes entities, removes formatting tags and zero-width characters, collapses whitespace.
pub fn normalize_text(text: &str) -> String {
	let stripped = strip_tags(&decode_entities(text));
	let without_zero_width: String = stripped.chars().filter(|&c| c != '\u{200B}' && c != '\u{FEFF}').collect();
	js::trim(&js::collapse_spaces(&without_zero_width)).to_string()
}

const NAMED_ENTITIES: &[(&str, &str)] = &[
	("amp", "&"),
	("lt", "<"),
	("gt", ">"),
	("quot", "\""),
	("apos", "'"),
	("nbsp", "\u{a0}"),
	("hellip", "…"),
	("ndash", "–"),
	("mdash", "—"),
	("lsquo", "‘"),
	("rsquo", "’"),
	("ldquo", "“"),
	("rdquo", "”"),
	("laquo", "«"),
	("raquo", "»"),
	("bull", "•"),
	("middot", "·"),
	("copy", "©"),
	("reg", "®"),
	("trade", "™"),
	("deg", "°"),
	("shy", ""),
];

/// Decodes numeric and common named HTML entities (`/&(#x[0-9a-f]+|#\d+|[a-z]+);/gi`).
/// Unknown entities are left untouched.
pub fn decode_entities(text: &str) -> String {
	let mut out = String::with_capacity(text.len());
	let mut rest = text;
	while let Some(amp) = rest.find('&') {
		out.push_str(&rest[..amp]);
		let after = &rest[amp + 1..];
		match entity(after) {
			Some((len, replacement)) => {
				match replacement {
					Some(value) => out.push_str(&value),
					None => out.push_str(&rest[amp..amp + 1 + len]),
				}
				rest = &after[len..];
			}
			None => {
				out.push('&');
				rest = after;
			}
		}
	}
	out.push_str(rest);
	out
}

/// The entity at the start of `s` (after the `&`): its length including the `;`, and its
/// replacement (`None` for an unknown or invalid one, which stays as it is).
fn entity(s: &str) -> Option<(usize, Option<String>)> {
	let bytes = s.as_bytes();
	let run =
		|from: usize, accept: fn(&u8) -> bool| bytes[from.min(bytes.len())..].iter().take_while(|b| accept(b)).count();
	if bytes.first() == Some(&b'#') {
		if matches!(bytes.get(1), Some(b'x') | Some(b'X')) {
			let digits = run(2, u8::is_ascii_hexdigit);
			if digits > 0 && bytes.get(2 + digits) == Some(&b';') {
				let code = u64::from_str_radix(&s[2..2 + digits.min(12)], 16).ok().filter(|_| digits <= 12);
				return Some((2 + digits + 1, code.and_then(code_point)));
			}
		}
		let digits = run(1, u8::is_ascii_digit);
		if digits > 0 && bytes.get(1 + digits) == Some(&b';') {
			let code = s[1..1 + digits].trim_start_matches('0');
			let code = if code.len() > 12 { None } else { Some(code.parse::<u64>().unwrap_or(0)) };
			return Some((1 + digits + 1, code.and_then(code_point)));
		}
		return None;
	}
	let letters = run(0, u8::is_ascii_alphabetic);
	if letters > 0 && bytes.get(letters) == Some(&b';') {
		let name = s[..letters].to_ascii_lowercase();
		let value = NAMED_ENTITIES.iter().find(|(key, _)| *key == name).map(|(_, value)| value.to_string());
		return Some((letters + 1, value));
	}
	None
}

/// `String.fromCodePoint(code)` for 0 < code <= 0x10FFFF. A lone surrogate becomes U+FFFD,
/// as it does when JavaScript writes such a string out.
fn code_point(code: u64) -> Option<String> {
	if code == 0 || code > 0x10FFFF {
		return None;
	}
	Some(char::from_u32(code as u32).unwrap_or('\u{FFFD}').to_string())
}

/// Removes tags: `/<\/?[a-z][^<>]*>/gi`.
pub fn strip_tags(text: &str) -> String {
	let mut out = String::with_capacity(text.len());
	let mut rest = text;
	while let Some(lt) = rest.find('<') {
		out.push_str(&rest[..lt]);
		let after = &rest[lt + 1..];
		let name_at = usize::from(after.starts_with('/'));
		let is_tag = after[name_at..].chars().next().is_some_and(|c| c.is_ascii_alphabetic());
		if is_tag {
			let body = &after[name_at..];
			if let Some(end) = body.find(['<', '>'])
				&& body.as_bytes()[end] == b'>'
			{
				rest = &body[end + 1..];
				continue;
			}
		}
		out.push('<');
		rest = after;
	}
	out.push_str(rest);
	out
}

/// `/\s*\(auto-generated\)\s*$/i` removed, then trimmed.
fn clean_track_name(name: &str) -> String {
	let trimmed = js::trim_end(name);
	let suffix = "(auto-generated)";
	let without = if trimmed.len() >= suffix.len()
		&& trimmed.is_char_boundary(trimmed.len() - suffix.len())
		&& trimmed[trimmed.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
	{
		&trimmed[..trimmed.len() - suffix.len()]
	} else {
		trimmed
	};
	js::trim(without).to_string()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn decodes_numeric_entities_safely() {
		assert_eq!(decode_entities("&#0; &#1114112; &#65;"), "&#0; &#1114112; A");
		assert_eq!(decode_entities("&#x41;&#X41;&#065;&amp;&AMP;&unknown;&#x;&#12a;&"), "AAA&&&unknown;&#x;&#12a;&");
	}

	#[test]
	fn strips_tags() {
		assert_eq!(strip_tags("<b>bold</b> a < b > c <1>x</1> <a<b>c"), "bold a < b > c <1>x</1> <ac");
	}

	#[test]
	fn cleans_track_names() {
		assert_eq!(clean_track_name("English (auto-generated)  "), "English");
		assert_eq!(clean_track_name("English (AUTO-GENERATED)"), "English");
		assert_eq!(clean_track_name("(auto-generated)"), "");
	}

	fn player(name: &str) -> Value {
		let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
		serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
	}

	fn segment(text: &str, start: f64, duration: f64) -> Segment {
		Segment { text: text.into(), start, duration }
	}

	#[test]
	fn reads_manual_and_generated_tracks() {
		let info = extract_captions(&player("player-multi.json"), "dQw4w9WgXcQ").unwrap();
		let tracks: Vec<String> = info
			.tracks
			.iter()
			.map(|t| format!("{}:{}", t.track.language_code, if t.track.is_generated { "asr" } else { "manual" }))
			.collect();
		assert_eq!(tracks, ["en:manual", "en:asr", "de-DE:manual", "ja:manual", "pt-BR:manual", "es-419:manual"]);
		assert_eq!(info.tracks[1].track.language, "English");
		assert!(extract_captions(&player("player-no-captions.json"), "x").unwrap().tracks.is_empty());
	}

	#[test]
	fn reports_a_changed_track_structure() {
		let broken = serde_json::json!({ "captions": { "playerCaptionsTracklistRenderer": { "captionTracks": [{ "name": {} }] } } });
		assert_eq!(extract_captions(&broken, "x").err().map(|e| e.code), Some(crate::error::ErrorCode::ApiChanged));
	}

	#[test]
	fn original_language_of_the_video() {
		let language = |data: &Value| original_language(&extract_captions(data, "x").unwrap());
		// The language of the automatic captions.
		assert_eq!(language(&player("player-multi.json")).as_deref(), Some("en"));
		assert_eq!(language(&player("player-cs.json")).as_deref(), Some("cs"));
		// Every dub of an auto-dubbed video has its own automatic captions; the first one is Arabic.
		let dubbed = player("player-dubbed.json");
		let info = extract_captions(&dubbed, "dt3hHcPEEFQ").unwrap();
		assert_eq!(info.tracks[0].track.language_code, "ar");
		assert_eq!(info.audio_language.as_deref(), Some("en-US"));
		assert_eq!(original_language(&info).as_deref(), Some("en-US"));
		// Without streaming data, the default audio track decides.
		let mut without_streaming = dubbed.clone();
		without_streaming.as_object_mut().unwrap().remove("streamingData");
		assert_eq!(language(&without_streaming).as_deref(), Some("en-US"));
		// Several automatic tracks and no audio track IDs: no guessing.
		let mut no_ids = without_streaming.clone();
		for track in no_ids["captions"]["playerCaptionsTracklistRenderer"]["audioTracks"].as_array_mut().unwrap() {
			track.as_object_mut().unwrap().remove("audioTrackId");
		}
		assert_eq!(language(&no_ids), None);
		// The default caption track follows the interface language, not the video.
		let zoo = extract_captions(&player("player-zoo.json"), "x").unwrap();
		assert_eq!(zoo.default_track_index, Some(0.0));
		assert_eq!(original_language(&zoo), None);
	}

	#[test]
	fn original_language_is_unknown_when_there_is_nothing_to_go_by() {
		let track = |code: &str| CaptionTrack {
			track: crate::types::Track {
				language: "German".into(),
				language_code: code.into(),
				is_generated: false,
				is_translatable: false,
				translation_languages: Vec::new(),
			},
			base_url: String::new(),
		};
		let info = |tracks| CaptionInfo { tracks, default_track_index: None, audio_language: None };
		assert_eq!(original_language(&info(vec![track("de"), track("fr")])), None);
		assert_eq!(original_language(&info(vec![track("de")])).as_deref(), Some("de"));
	}

	#[test]
	fn drops_cues_that_repeat_the_previous_text_at_the_same_time() {
		let segments = normalize_segments(vec![
			segment("We are trapped", 0.0, 1.8),
			segment("We are trapped\u{200b}", 0.0, 2.2),
			segment("inside this house", 2.5, 2.0),
		]);
		assert_eq!(segments, vec![segment("We are trapped", 0.0, 2.2), segment("inside this house", 2.5, 2.0)]);
	}

	#[test]
	fn keeps_repeated_speech() {
		let starts = |segments: Vec<Segment>| normalize_segments(segments).iter().map(|s| s.start).collect::<Vec<_>>();
		let no = |start| segment("No.", start, 1.0);
		assert_eq!(
			starts(vec![no(0.0), no(1.0), no(5.0), segment("Yes", 6.0, 1.0), no(7.0)]),
			[0.0, 1.0, 5.0, 6.0, 7.0]
		);
		// Automatic captions stay on screen until the next line has scrolled in, so consecutive
		// cues overlap even when the speaker repeats a sentence.
		let overlapping = vec![segment("come on come on", 12.559, 4.48), segment("come on come on", 14.36, 5.28)];
		assert_eq!(normalize_segments(overlapping).len(), 2);
	}

	#[test]
	fn rounds_to_milliseconds_and_clamps_negatives() {
		let segments = normalize_segments(vec![Segment { text: "x".into(), start: -1.0, duration: 0.1 + 0.2 }]);
		assert_eq!(segments, vec![Segment { text: "x".into(), start: 0.0, duration: 0.3 }]);
	}
}
