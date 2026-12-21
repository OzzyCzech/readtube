use super::config::{ID_PATH_PREFIXES, SHORT_LINK_HOSTS, YOUTUBE_HOSTS};
use super::url::Url;
use crate::error::{Error, ErrorCode, Result};
use crate::js;

/// YouTube video IDs are 11 characters from the URL-safe base64 alphabet.
pub fn is_video_id(value: &str) -> bool {
	value.len() == 11 && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Extracts the video ID from a YouTube URL or validates a bare video ID.
///
/// Accepts watch, `youtu.be`, Shorts, embed and live URLs, with or without a scheme and with
/// any extra query parameters. Only YouTube hostnames are accepted.
pub fn parse_video_id(input: &str) -> Result<String> {
	let value = js::trim(input);
	if is_video_id(value) {
		return Ok(value.to_string());
	}
	if let Some(id) = id_from_url(value)
		&& is_video_id(&id)
	{
		return Ok(id);
	}
	let message = if value.is_empty() {
		"No video URL or ID was provided.".to_string()
	} else {
		format!("\"{}\" is not a YouTube video ID or a supported YouTube URL.", truncate(value))
	};
	Err(Error::new(ErrorCode::InvalidVideoId, message))
}

fn id_from_url(value: &str) -> Option<String> {
	if value.is_empty() || value.chars().any(js::is_space) {
		return None;
	}
	let url = if has_scheme(value) { Url::parse(value, None)? } else { Url::parse(&format!("https://{value}"), None)? };
	if url.scheme != "https" && url.scheme != "http" {
		return None;
	}
	if !url.username.is_empty() || !url.password.is_empty() || url.port.is_some() {
		return None;
	}

	let segments: Vec<&str> = url.path.split('/').filter(|s| !s.is_empty()).collect();
	if SHORT_LINK_HOSTS.contains(&url.host.as_str()) {
		return segments.first().map(|s| s.to_string());
	}
	if !YOUTUBE_HOSTS.contains(&url.host.as_str()) {
		return None;
	}
	if segments.first() == Some(&"watch") {
		return url.query_param("v").or_else(|| segments.get(1).map(|s| s.to_string()));
	}
	if segments.len() >= 2 && ID_PATH_PREFIXES.contains(&segments[0]) {
		return Some(segments[1].to_string());
	}
	None
}

/// `/^[a-z][a-z0-9+.-]*:\/\//i`
fn has_scheme(value: &str) -> bool {
	let Some(index) = value.find("://") else { return false };
	let scheme = &value[..index];
	let mut chars = scheme.chars();
	matches!(chars.next(), Some(c) if c.is_ascii_alphabetic())
		&& chars.all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
}

fn truncate(value: &str) -> String {
	if js::utf16_len(value) > 80 { format!("{}…", js::slice_utf16(value, 80)) } else { value.to_string() }
}
