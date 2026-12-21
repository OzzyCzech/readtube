//! Output formats. Formatting is independent of retrieval, so a transcript can be fetched once
//! (or read from the cache) and rendered in any format.

use crate::js;
use crate::types::{Chapter, Segment, Transcript};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
	Text,
	Markdown,
	Json,
	Srt,
	Vtt,
}

impl Format {
	/// The file extension `--output` uses for one file per video.
	pub fn extension(self) -> &'static str {
		match self {
			Format::Text => "txt",
			Format::Markdown => "md",
			Format::Json => "json",
			Format::Srt => "srt",
			Format::Vtt => "vtt",
		}
	}
}

/// Formats a transcript. `timestamps` applies to text and Markdown.
pub fn format_transcript(transcript: &Transcript, format: Format, timestamps: bool) -> String {
	match format {
		Format::Text => format_text(transcript, timestamps),
		Format::Markdown => format_markdown(transcript, timestamps),
		Format::Json => transcript.to_json().pretty(),
		Format::Srt => format_srt(transcript),
		Format::Vtt => format_vtt(transcript),
	}
}

/// Plain text without metadata. Paragraphs by default; with timestamps, one `[mm:ss] text`
/// line per segment.
pub fn format_text(transcript: &Transcript, timestamps: bool) -> String {
	if timestamps {
		let hours = needs_hours(&transcript.segments);
		return transcript
			.segments
			.iter()
			.map(|segment| format!("[{}] {}", format_clock(segment.start, hours), segment.text))
			.collect::<Vec<_>>()
			.join("\n");
	}
	to_paragraphs(&transcript.segments).join("\n\n")
}

/// Markdown document for people and AI agents: a header with the video details followed by
/// the transcript. With timestamps, each segment is a list item linking to that moment of the
/// video. When the video has chapters, each chapter gets a heading linking to its start, and
/// paragraphs never cross a chapter boundary.
pub fn format_markdown(transcript: &Transcript, timestamps: bool) -> String {
	let body = transcript_body(transcript, timestamps);
	let video = &transcript.video;
	let mut lines = vec![
		format!("# {}", video.title.as_deref().unwrap_or("Transcript")),
		String::new(),
		format!("- Source: {}", video.url),
	];
	if let Some(author) = &video.author {
		lines.push(format!("- Author: {author}"));
	}
	if let Some(duration) = video.duration {
		lines.push(format!("- Duration: {}", format_clock(duration, duration >= 3600.0)));
	}
	lines.push(format!("- Language: {} ({})", transcript.language, transcript.language_code));
	lines.push(format!(
		"- Transcript: {}",
		if transcript.is_generated { "Automatically generated" } else { "Manually created" }
	));
	lines.push(String::new());
	lines.push("## Transcript".to_string());
	let header = lines.join("\n");
	if body.is_empty() { header } else { format!("{header}\n\n{body}") }
}

fn transcript_body(transcript: &Transcript, timestamps: bool) -> String {
	let chapters: &[Chapter] = transcript.video.chapters.as_deref().unwrap_or(&[]);
	let hours = needs_hours(&transcript.segments) || chapters.last().map_or(0.0, |c| c.start) >= 3600.0;
	let render = |segments: &[&Segment]| -> String {
		if timestamps {
			segments
				.iter()
				.map(|segment| format!("- {} {}", link(transcript, segment.start, hours), segment.text))
				.collect::<Vec<_>>()
				.join("\n")
		} else {
			let owned: Vec<Segment> = segments.iter().map(|s| (*s).clone()).collect();
			to_paragraphs(&owned).join("\n\n")
		}
	};
	if chapters.is_empty() {
		return render(&transcript.segments.iter().collect::<Vec<_>>());
	}
	chapters
		.iter()
		.enumerate()
		.map(|(index, chapter)| {
			let end = chapters.get(index + 1).map_or(f64::INFINITY, |next| next.start);
			let segments: Vec<&Segment> = transcript
				.segments
				.iter()
				.filter(|segment| (index == 0 || segment.start >= chapter.start) && segment.start < end)
				.collect();
			let heading = format!("### {} {}", link(transcript, chapter.start, hours), chapter.title);
			let text = render(&segments);
			if text.is_empty() { heading } else { format!("{heading}\n\n{text}") }
		})
		.collect::<Vec<_>>()
		.join("\n\n")
}

/// `[mm:ss](watch URL&t=…s)`: a clock linking to that moment of the video.
fn link(transcript: &Transcript, seconds: f64, hours: bool) -> String {
	format!("[{}]({}&t={}s)", format_clock(seconds, hours), transcript.video.url, js::format_number(seconds.floor()))
}

/// SubRip (`.srt`) subtitles.
pub fn format_srt(transcript: &Transcript) -> String {
	let segments = &transcript.segments;
	let cues: Vec<String> = segments
		.iter()
		.enumerate()
		.map(|(index, segment)| {
			format!(
				"{}\n{} --> {}\n{}",
				index + 1,
				format_cue_time(segment.start, ','),
				format_cue_time(cue_end(segments, index), ','),
				segment.text
			)
		})
		.collect();
	if cues.is_empty() { String::new() } else { format!("{}\n", cues.join("\n\n")) }
}

/// WebVTT (`.vtt`) subtitles. Cue text is escaped, so `-->`, `<` and `&` survive parsing.
pub fn format_vtt(transcript: &Transcript) -> String {
	let segments = &transcript.segments;
	let cues: Vec<String> = segments
		.iter()
		.enumerate()
		.map(|(index, segment)| {
			let text = segment.text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
			format!(
				"{} --> {}\n{}",
				format_cue_time(segment.start, '.'),
				format_cue_time(cue_end(segments, index), '.'),
				text
			)
		})
		.collect();
	if cues.is_empty() { "WEBVTT\n".to_string() } else { format!("WEBVTT\n\n{}\n", cues.join("\n\n")) }
}

/// A pause this long (seconds) between captions starts a new paragraph.
const PAUSE: f64 = 2.0;
/// Paragraphs longer than this (in UTF-16 code units) break at the next sentence end.
const SOFT_LIMIT: usize = 500;
/// Paragraphs longer than this break at the next caption, even without punctuation.
const HARD_LIMIT: usize = 1500;

/// Joins caption segments into readable paragraphs. Breaks on speaker changes (`>>`), pauses,
/// and at sentence ends once a paragraph gets long. The text itself is not changed.
pub fn to_paragraphs(segments: &[Segment]) -> Vec<String> {
	let mut paragraphs = Vec::new();
	let mut current = String::new();
	let mut current_len = 0;
	let mut previous: Option<&Segment> = None;
	for segment in segments {
		if !current.is_empty()
			&& let Some(previous) = previous
		{
			let pause = segment.start - (previous.start + previous.duration);
			if is_speaker_change(&segment.text)
				|| pause >= PAUSE
				|| (current_len >= SOFT_LIMIT && ends_sentence(&current))
				|| current_len >= HARD_LIMIT
			{
				paragraphs.push(std::mem::take(&mut current));
				current_len = 0;
			}
		}
		if !current.is_empty() {
			current.push(' ');
			current_len += 1;
		}
		current.push_str(&segment.text);
		current_len += js::utf16_len(&segment.text);
		previous = Some(segment);
	}
	if !current.is_empty() {
		paragraphs.push(current);
	}
	paragraphs
}

/// `/^(>>|-\s)/`
fn is_speaker_change(text: &str) -> bool {
	text.starts_with(">>") || text.strip_prefix('-').and_then(|rest| rest.chars().next()).is_some_and(js::is_space)
}

/// `/[.!?…]["')\]]*$/`
fn ends_sentence(text: &str) -> bool {
	let trimmed = text.trim_end_matches(['"', '\'', ')', ']']);
	trimmed.ends_with(['.', '!', '?', '…'])
}

/// `m:ss`-style clock (`03:07`, or `1:03:07` with hours), rounded down to whole seconds.
pub fn format_clock(seconds: f64, with_hours: bool) -> String {
	let total = js::non_negative(seconds.floor()) as u64;
	let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
	if with_hours { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") }
}

/// Subtitle cue time: `HH:MM:SS,mmm` (SRT) or `HH:MM:SS.mmm` (WebVTT).
fn format_cue_time(seconds: f64, separator: char) -> String {
	let total = js::non_negative(js::round(seconds * 1000.0)) as u64;
	let ms = total % 1000;
	let s = (total / 1000) % 60;
	let m = (total / 60_000) % 60;
	let h = total / 3_600_000;
	format!("{h:02}:{m:02}:{s:02}{separator}{ms:03}")
}

/// Whether clocks in this transcript need an hour field.
fn needs_hours(segments: &[Segment]) -> bool {
	segments.last().is_some_and(|last| last.start + last.duration >= 3600.0)
}

/// End time of a cue for subtitle output. Overlapping cues are cut at the start of the next
/// cue, so players do not stack rolling automatic captions.
fn cue_end(segments: &[Segment], index: usize) -> f64 {
	let segment = &segments[index];
	let end = segment.start + segment.duration;
	match segments.get(index + 1) {
		Some(next) if next.start < end && next.start >= segment.start => next.start,
		_ => end,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn segment(text: &str, start: f64, duration: f64) -> Segment {
		Segment { text: text.to_string(), start, duration }
	}

	#[test]
	fn clocks() {
		assert_eq!(format_clock(187.9, false), "03:07");
		assert_eq!(format_clock(3787.0, true), "1:03:07");
		assert_eq!(format_cue_time(3601.2345, ','), "01:00:01,235");
		assert_eq!(format_cue_time(0.0005, '.'), "00:00:00.001");
	}

	#[test]
	fn paragraphs_break_on_speakers_and_pauses() {
		let segments = [
			segment(">> Hi.", 0.0, 1.0),
			segment("there", 1.0, 1.0),
			segment(">> Hello.", 2.0, 1.0),
			segment("- Yes", 3.0, 1.0),
			segment("-no", 4.0, 1.0),
			segment("later", 7.0, 1.0),
		];
		assert_eq!(to_paragraphs(&segments), [">> Hi. there", ">> Hello.", "- Yes -no", "later"]);
	}

	#[test]
	fn sentence_ends() {
		assert!(ends_sentence("Done.\")"));
		assert!(ends_sentence("Really?!"));
		assert!(ends_sentence("Wait…"));
		assert!(!ends_sentence("no end"));
		assert!(!ends_sentence("quote\""));
	}
}
