//! Retrieving transcripts, caption tracks and video details: one session (at most three
//! requests) per operation.

use crate::error::{Error, ErrorCode, Result};
use crate::js;
use crate::types::{Track, Transcript, VideoMetadata};
use crate::youtube::captions::{
	CaptionInfo, CaptionTrack, array_index, caption_url, extract_captions, original_language, parse_captions,
};
use crate::youtube::client::{RequestOptions, Session, assert_playable, extract_metadata};
use crate::youtube::video_id::parse_video_id;
use serde_json::Value;

/// Which caption track to pick.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Selection {
	/// Language codes in order of preference. Without them, the video's original (spoken)
	/// language is used.
	pub languages: Vec<String>,
	/// Only consider automatic captions.
	pub generated_only: bool,
}

/// Retrieves a transcript of a YouTube video.
///
/// Without languages, the video's original language is used, preferring manually created
/// captions over automatic ones.
pub fn get_transcript(input: &str, options: RequestOptions, selection: &Selection) -> Result<Transcript> {
	let (mut session, player, video) = load_video(input, options)?;
	assert_playable(&player, &session.video_id)?;

	let captions = extract_captions(&player, &session.video_id)?;
	if captions.tracks.is_empty() {
		return Err(Error::new(ErrorCode::TranscriptsDisabled, "This video has no captions.").video(&session.video_id));
	}
	let track = select_track(&captions, selection, &session.video_id)?;
	let url = caption_url(&track.base_url, &session.video_id)?;
	let body = session.fetch_caption_data(&url)?;
	let segments = parse_captions(&body, &session.video_id)?;
	Ok(Transcript {
		video,
		language: track.track.language.clone(),
		language_code: track.track.language_code.clone(),
		is_generated: track.track.is_generated,
		segments,
	})
}

/// Lists the caption tracks available for a video; empty when the video has no captions.
pub fn list_transcripts(input: &str, options: RequestOptions) -> Result<Vec<Track>> {
	let (session, player, _) = load_video(input, options)?;
	assert_playable(&player, &session.video_id)?;
	Ok(extract_captions(&player, &session.video_id)?.tracks.into_iter().map(|track| track.track).collect())
}

/// Retrieves video details (title, channel, duration, …) as reported by YouTube.
pub fn get_video_metadata(input: &str, options: RequestOptions) -> Result<VideoMetadata> {
	let (session, player, video) = load_video(input, options)?;
	if player.get("videoDetails").is_none() {
		assert_playable(&player, &session.video_id)?;
		return Err(Error::new(ErrorCode::VideoUnavailable, "YouTube returned no details for this video.")
			.video(&session.video_id));
	}
	Ok(video)
}

/// Fetches the player response once per operation; everything else is derived from it.
fn load_video<'a>(input: &str, options: RequestOptions<'a>) -> Result<(Session<'a>, Value, VideoMetadata)> {
	let video_id = parse_video_id(input)?;
	let mut session = Session::new(&video_id, options);
	let player = session.fetch_player_response()?;
	let video = extract_metadata(&video_id, &player);
	Ok((session, player, video))
}

/// Picks the caption track.
///
/// - Languages are tried in order; within a language, manual captions win unless only
///   automatic captions are wanted. A bare code matches regional variants ("en" → "en-GB"), a
///   regional code also matches the bare code ("pt-BR" → "pt").
/// - Without languages, the original language of the video is used.
pub fn select_track<'a>(captions: &'a CaptionInfo, selection: &Selection, video_id: &str) -> Result<&'a CaptionTrack> {
	let pool: Vec<usize> = (0..captions.tracks.len())
		.filter(|&i| !selection.generated_only || captions.tracks[i].track.is_generated)
		.collect();
	let available = describe_tracks(&captions.tracks);
	if pool.is_empty() {
		return Err(Error::new(
			ErrorCode::TranscriptNotFound,
			format!("This video has no automatically generated captions. Available: {available}."),
		)
		.video(video_id));
	}

	let prefer_generated = selection.generated_only;
	let languages: Vec<String> =
		selection.languages.iter().map(|code| js::trim(code).to_string()).filter(|code| !code.is_empty()).collect();
	let index = if !languages.is_empty() {
		match find_track(captions, &pool, &languages, prefer_generated) {
			Some(index) => index,
			None => {
				let kind = if selection.generated_only { "automatic captions" } else { "captions" };
				return Err(Error::new(
					ErrorCode::LanguageNotAvailable,
					format!("No {kind} in the requested language ({}). Available: {available}.", languages.join(", ")),
				)
				.video(video_id));
			}
		}
	} else {
		let original = original_language(captions);
		let fallback = array_index(&captions.tracks, captions.default_track_index.unwrap_or(-1.0))
			.map(|_| captions.default_track_index.unwrap_or(0.0) as usize);
		original
			.and_then(|language| find_track(captions, &pool, &[language], prefer_generated))
			.or_else(|| fallback.filter(|index| pool.contains(index)))
			.unwrap_or(pool[0])
	};
	Ok(&captions.tracks[index])
}

/// Index of the best track in the pool for the first requested language that has one.
fn find_track(captions: &CaptionInfo, pool: &[usize], languages: &[String], prefer_generated: bool) -> Option<usize> {
	for requested in languages {
		let best = pool
			.iter()
			.enumerate()
			.filter_map(|(position, &index)| {
				let track = &captions.tracks[index].track;
				match_rank(requested, &track.language_code)
					.map(|rank| ((track.is_generated != prefer_generated, rank, position), index))
			})
			.min_by_key(|(key, _)| *key);
		if let Some((_, index)) = best {
			return Some(index);
		}
	}
	None
}

/// Legacy codes YouTube still uses for some languages.
const LANGUAGE_ALIASES: &[(&str, &str)] =
	&[("he", "iw"), ("iw", "he"), ("id", "in"), ("in", "id"), ("yi", "ji"), ("ji", "yi")];

/// 0 = exact match, 1 = same language with or without region, `None` = no match.
fn match_rank(requested: &str, available: &str) -> Option<u8> {
	let want = normalize_code(requested);
	let have = normalize_code(available);
	if want == have || LANGUAGE_ALIASES.iter().any(|(from, to)| *from == want && *to == have) {
		return Some(0);
	}
	let want_base = want.split('-').next().unwrap_or(&want);
	let have_base = have.split('-').next().unwrap_or(&have);
	if want == want_base && have_base == want {
		return Some(1);
	}
	if want != want_base && have == have_base && have == want_base {
		return Some(1);
	}
	None
}

fn normalize_code(code: &str) -> String {
	js::trim(code).to_lowercase().replace('_', "-")
}

fn describe_tracks(tracks: &[CaptionTrack]) -> String {
	tracks
		.iter()
		.map(|t| format!("{}{}", t.track.language_code, if t.track.is_generated { " (auto-generated)" } else { "" }))
		.collect::<Vec<_>>()
		.join(", ")
}

#[cfg(test)]
mod tests {
	use super::*;

	fn track(code: &str, generated: bool) -> CaptionTrack {
		CaptionTrack {
			track: Track {
				language: code.to_string(),
				language_code: code.to_string(),
				is_generated: generated,
				is_translatable: false,
				translation_languages: Vec::new(),
			},
			base_url: String::new(),
		}
	}

	fn info(tracks: &[(&str, bool)]) -> CaptionInfo {
		CaptionInfo {
			tracks: tracks.iter().map(|(code, generated)| track(code, *generated)).collect(),
			..Default::default()
		}
	}

	fn pick(captions: &CaptionInfo, languages: &[&str], generated_only: bool) -> Result<String> {
		let selection = Selection { languages: languages.iter().map(|s| s.to_string()).collect(), generated_only };
		select_track(captions, &selection, "x")
			.map(|t| format!("{}{}", t.track.language_code, if t.track.is_generated { " (auto)" } else { "" }))
	}

	#[test]
	fn defaults_to_manual_captions_in_the_original_language() {
		let captions = info(&[("de", false), ("en", false), ("en", true)]);
		assert_eq!(pick(&captions, &[], false).unwrap(), "en");
	}

	#[test]
	fn defaults_to_the_default_track_then_the_first() {
		let mut captions = info(&[("de", false), ("fr", false)]);
		assert_eq!(pick(&captions, &[], false).unwrap(), "de");
		captions.default_track_index = Some(1.0);
		assert_eq!(pick(&captions, &[], false).unwrap(), "fr");
		captions.default_track_index = Some(7.0);
		assert_eq!(pick(&captions, &[], false).unwrap(), "de");
	}

	#[test]
	fn generated_only_picks_automatic_captions() {
		let captions = info(&[("en", false), ("en", true), ("de", false)]);
		assert_eq!(pick(&captions, &["en"], true).unwrap(), "en (auto)");
		let error = pick(&captions, &["de"], true).unwrap_err();
		assert_eq!(error.code, ErrorCode::LanguageNotAvailable);
		assert_eq!(
			error.message,
			"No automatic captions in the requested language (de). Available: en, en (auto-generated), de."
		);
		let manual = info(&[("en", false)]);
		assert_eq!(pick(&manual, &[], true).unwrap_err().code, ErrorCode::TranscriptNotFound);
	}

	#[test]
	fn matches_regions_aliases_and_case() {
		let captions = info(&[("en-GB", false), ("pt", false), ("iw", false), ("en", true)]);
		assert_eq!(pick(&captions, &["en"], false).unwrap(), "en-GB");
		assert_eq!(pick(&captions, &["pt-BR"], false).unwrap(), "pt");
		assert_eq!(pick(&captions, &["HE"], false).unwrap(), "iw");
		assert_eq!(pick(&captions, &["EN_gb"], false).unwrap(), "en-GB");
		assert_eq!(pick(&captions, &["en-US"], false).unwrap(), "en (auto)");
		assert!(pick(&captions, &["pt-PT", "fr"], false).is_ok());
		assert_eq!(pick(&captions, &["fr-CA"], false).unwrap_err().code, ErrorCode::LanguageNotAvailable);
	}

	#[test]
	fn respects_the_order_of_preferences() {
		let captions = info(&[("de", false), ("en", false)]);
		assert_eq!(pick(&captions, &["fr", "en", "de"], false).unwrap(), "en");
		assert_eq!(pick(&captions, &[" ", "de"], false).unwrap(), "de");
	}
}
