//! What ReadTube returns. All times and durations are in seconds (fractional, millisecond
//! precision). The JSON shapes are part of the CLI's output (`--json`) and of the cache.

use crate::js::Json;
use serde_json::Value;

/// One caption cue.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
	/// Normalized caption text: entities decoded, tags removed, whitespace collapsed.
	pub text: String,
	/// When the caption appears, in seconds from the start of the video.
	pub start: f64,
	/// How long the caption stays on screen. Consecutive segments can overlap.
	pub duration: f64,
}

/// A chapter from the video description.
#[derive(Debug, Clone, PartialEq)]
pub struct Chapter {
	pub title: String,
	/// Start of the chapter in seconds from the start of the video.
	pub start: f64,
}

/// Video details reported by YouTube. Fields YouTube does not provide are `None`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoMetadata {
	/// 11-character video ID.
	pub id: String,
	/// Canonical watch URL.
	pub url: String,
	pub title: Option<String>,
	/// Channel name.
	pub author: Option<String>,
	pub channel_id: Option<String>,
	/// Video length in seconds.
	pub duration: Option<f64>,
	/// URL of the largest available thumbnail.
	pub thumbnail: Option<String>,
	pub description: Option<String>,
	/// Chapters the creator listed in the description, by YouTube's rules.
	pub chapters: Option<Vec<Chapter>>,
}

/// A caption track available for a video.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
	/// Human-readable language name, in English (e.g. "Czech").
	pub language: String,
	/// Language code as used by YouTube (e.g. "cs", "en", "pt-BR").
	pub language_code: String,
	/// `true` for automatic speech recognition (ASR) captions.
	pub is_generated: bool,
	/// Whether YouTube offers machine translation of this track.
	pub is_translatable: bool,
	/// Language codes this track can be machine-translated into.
	pub translation_languages: Vec<String>,
}

/// A retrieved transcript.
#[derive(Debug, Clone, PartialEq)]
pub struct Transcript {
	pub video: VideoMetadata,
	/// Language name of the returned text.
	pub language: String,
	/// Language code of the returned text.
	pub language_code: String,
	/// `true` when the track is automatic speech recognition (ASR).
	pub is_generated: bool,
	pub segments: Vec<Segment>,
}

impl Segment {
	pub fn to_json(&self) -> Json {
		Json::Object(vec![
			("text".into(), Json::str(&self.text)),
			("start".into(), Json::Number(self.start)),
			("duration".into(), Json::Number(self.duration)),
		])
	}

	fn from_json(value: &Value) -> Option<Segment> {
		Some(Segment {
			text: value.get("text")?.as_str()?.to_string(),
			start: value.get("start")?.as_f64()?,
			duration: value.get("duration")?.as_f64()?,
		})
	}
}

impl Chapter {
	pub fn to_json(&self) -> Json {
		Json::Object(vec![("title".into(), Json::str(&self.title)), ("start".into(), Json::Number(self.start))])
	}

	fn from_json(value: &Value) -> Option<Chapter> {
		Some(Chapter { title: value.get("title")?.as_str()?.to_string(), start: value.get("start")?.as_f64()? })
	}
}

impl VideoMetadata {
	pub fn to_json(&self) -> Json {
		let mut entries = vec![("id".into(), Json::str(&self.id)), ("url".into(), Json::str(&self.url))];
		let mut text = |key: &str, value: &Option<String>| {
			if let Some(value) = value {
				entries.push((key.into(), Json::str(value)));
			}
		};
		text("title", &self.title);
		text("author", &self.author);
		text("channelId", &self.channel_id);
		if let Some(duration) = self.duration {
			entries.push(("duration".into(), Json::Number(duration)));
		}
		if let Some(thumbnail) = &self.thumbnail {
			entries.push(("thumbnail".into(), Json::str(thumbnail)));
		}
		if let Some(description) = &self.description {
			entries.push(("description".into(), Json::str(description)));
		}
		if let Some(chapters) = &self.chapters {
			entries.push(("chapters".into(), Json::Array(chapters.iter().map(Chapter::to_json).collect())));
		}
		Json::Object(entries)
	}

	/// Reads a cached value; `None` when it does not have the expected shape.
	pub fn from_json(value: &Value) -> Option<VideoMetadata> {
		let text = |key: &str| -> Option<Option<String>> {
			match value.get(key) {
				None => Some(None),
				Some(v) => Some(Some(v.as_str()?.to_string())),
			}
		};
		let chapters = match value.get("chapters") {
			None => None,
			Some(list) => Some(list.as_array()?.iter().map(Chapter::from_json).collect::<Option<Vec<_>>>()?),
		};
		let duration = match value.get("duration") {
			None => None,
			Some(v) => Some(v.as_f64()?),
		};
		Some(VideoMetadata {
			id: value.get("id")?.as_str()?.to_string(),
			url: value.get("url")?.as_str()?.to_string(),
			title: text("title")?,
			author: text("author")?,
			channel_id: text("channelId")?,
			duration,
			thumbnail: text("thumbnail")?,
			description: text("description")?,
			chapters,
		})
	}
}

impl Track {
	pub fn to_json(&self) -> Json {
		Json::Object(vec![
			("language".into(), Json::str(&self.language)),
			("languageCode".into(), Json::str(&self.language_code)),
			("isGenerated".into(), Json::Bool(self.is_generated)),
			("isTranslatable".into(), Json::Bool(self.is_translatable)),
			(
				"translationLanguages".into(),
				Json::Array(self.translation_languages.iter().map(|code| Json::str(code)).collect()),
			),
		])
	}

	pub fn from_json(value: &Value) -> Option<Track> {
		Some(Track {
			language: value.get("language")?.as_str()?.to_string(),
			language_code: value.get("languageCode")?.as_str()?.to_string(),
			is_generated: value.get("isGenerated")?.as_bool()?,
			is_translatable: value.get("isTranslatable")?.as_bool()?,
			translation_languages: value
				.get("translationLanguages")?
				.as_array()?
				.iter()
				.map(|code| code.as_str().map(str::to_string))
				.collect::<Option<Vec<_>>>()?,
		})
	}
}

impl Transcript {
	pub fn to_json(&self) -> Json {
		Json::Object(vec![
			("video".into(), self.video.to_json()),
			("language".into(), Json::str(&self.language)),
			("languageCode".into(), Json::str(&self.language_code)),
			("isGenerated".into(), Json::Bool(self.is_generated)),
			// ReadTube 0.6 could translate; the field stays so the JSON keeps its shape.
			("isTranslated".into(), Json::Bool(false)),
			("segments".into(), Json::Array(self.segments.iter().map(Segment::to_json).collect())),
		])
	}

	pub fn from_json(value: &Value) -> Option<Transcript> {
		Some(Transcript {
			video: VideoMetadata::from_json(value.get("video")?)?,
			language: value.get("language")?.as_str()?.to_string(),
			language_code: value.get("languageCode")?.as_str()?.to_string(),
			is_generated: value.get("isGenerated")?.as_bool()?,
			segments: value.get("segments")?.as_array()?.iter().map(Segment::from_json).collect::<Option<Vec<_>>>()?,
		})
	}
}
