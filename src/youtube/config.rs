//! Everything that depends on YouTube's current (unofficial) API lives here, so it can be
//! updated in one place when YouTube changes something.
//!
//! Last verified against live YouTube responses: 2026-12-21.

/// Origin of every request ReadTube makes. URLs are always built from a validated video ID.
pub const YOUTUBE_ORIGIN: &str = "https://www.youtube.com";

/// Hostnames accepted in user-supplied video URLs.
pub const YOUTUBE_HOSTS: &[&str] = &[
	"youtube.com",
	"www.youtube.com",
	"m.youtube.com",
	"music.youtube.com",
	"youtube-nocookie.com",
	"www.youtube-nocookie.com",
];

/// Hostnames of the short link service.
pub const SHORT_LINK_HOSTS: &[&str] = &["youtu.be", "www.youtu.be"];

/// URL path prefixes that are followed by the video ID.
pub const ID_PATH_PREFIXES: &[&str] = &["shorts", "embed", "live", "v", "e"];

pub fn watch_url(video_id: &str) -> String {
	format!("{YOUTUBE_ORIGIN}/watch?v={video_id}")
}

pub fn player_url(api_key: &str) -> String {
	// The key matched [A-Za-z0-9_-]+, so it needs no encoding.
	format!("{YOUTUBE_ORIGIN}/youtubei/v1/player?key={api_key}&prettyPrint=false")
}

/// InnerTube client used for the player request. The ANDROID client still returns caption URLs
/// that work without a PO token; the WEB client marks them with `exp=xpe`.
pub const INNERTUBE_CLIENT_NAME: &str = "ANDROID";
pub const INNERTUBE_CLIENT_VERSION: &str = "20.10.38";
pub const INNERTUBE_HL: &str = "en";

/// Headers sent with every request. English responses keep error detection stable.
pub const ACCEPT_LANGUAGE: &str = "en-US,en;q=0.9";
pub const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// Path of the timed text endpoint that serves caption tracks.
pub const TIMEDTEXT_PATH: &str = "/api/timedtext";

/// Caption format requested from the timed text endpoint. XML is parsed as a fallback.
pub const CAPTION_FORMAT: &str = "json3";

/// The watch page carries the InnerTube API key as `"INNERTUBE_API_KEY": "…"`.
pub const API_KEY_MARKER: &str = "\"INNERTUBE_API_KEY\":";

/// The consent wall shown in some regions posts to this exact form action…
pub const CONSENT_FORM_MARKER: &str = "action=\"https://consent.youtube.com/s\"";
/// …with the value to accept in this field.
pub const CONSENT_VALUE_MARKER: &str = "name=\"v\" value=\"";

pub const RECAPTCHA_MARKER: &str = "class=\"g-recaptcha\"";

/// Caption URLs carrying `exp=xpe` only work with a PO token.
pub const PO_TOKEN_PARAM: (&str, &str) = ("exp", "xpe");

/// Default time limit for a whole operation, in milliseconds.
pub const DEFAULT_TIMEOUT_MS: u64 = 30_000;

/// Retries for transient failures (network errors and HTTP 5xx). HTTP 429 is never retried.
pub const DEFAULT_RETRIES: u32 = 2;
pub const RETRY_DELAY_MS: u64 = 500;
