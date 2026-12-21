use std::fmt;

/// Machine-readable error codes. Every failure ReadTube reports about a video or YouTube
/// carries one of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
	/// The input is not a YouTube video ID or a supported YouTube URL.
	InvalidVideoId,
	/// The video does not exist, is private, or cannot be played.
	VideoUnavailable,
	/// The video has no captions at all.
	TranscriptsDisabled,
	/// Captions exist, but none match the requested type (automatic captions only).
	TranscriptNotFound,
	/// None of the requested languages is available.
	LanguageNotAvailable,
	/// The video requires sign-in to confirm the viewer's age.
	AgeRestricted,
	/// YouTube showed a cookie consent wall that could not be accepted.
	ConsentRequired,
	/// YouTube identified the requests as automated (bot check or CAPTCHA).
	IpBlocked,
	/// YouTube answered with HTTP 429 Too Many Requests.
	RateLimited,
	/// The caption URL requires a Proof of Origin token, which ReadTube does not generate.
	PoTokenRequired,
	/// The request failed at the network level or with an unexpected HTTP status.
	NetworkError,
	/// The operation exceeded the configured timeout.
	Timeout,
	/// The operation was interrupted.
	Aborted,
	/// YouTube returned an empty or malformed response.
	InvalidResponse,
	/// The response no longer has the structure ReadTube expects.
	ApiChanged,
}

impl ErrorCode {
	pub fn as_str(self) -> &'static str {
		match self {
			ErrorCode::InvalidVideoId => "INVALID_VIDEO_ID",
			ErrorCode::VideoUnavailable => "VIDEO_UNAVAILABLE",
			ErrorCode::TranscriptsDisabled => "TRANSCRIPTS_DISABLED",
			ErrorCode::TranscriptNotFound => "TRANSCRIPT_NOT_FOUND",
			ErrorCode::LanguageNotAvailable => "LANGUAGE_NOT_AVAILABLE",
			ErrorCode::AgeRestricted => "AGE_RESTRICTED",
			ErrorCode::ConsentRequired => "CONSENT_REQUIRED",
			ErrorCode::IpBlocked => "IP_BLOCKED",
			ErrorCode::RateLimited => "RATE_LIMITED",
			ErrorCode::PoTokenRequired => "PO_TOKEN_REQUIRED",
			ErrorCode::NetworkError => "NETWORK_ERROR",
			ErrorCode::Timeout => "TIMEOUT",
			ErrorCode::Aborted => "ABORTED",
			ErrorCode::InvalidResponse => "INVALID_RESPONSE",
			ErrorCode::ApiChanged => "API_CHANGED",
		}
	}
}

impl fmt::Display for ErrorCode {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(self.as_str())
	}
}

/// The error type for everything that can go wrong with a video or with YouTube.
#[derive(Debug, Clone, PartialEq)]
pub struct Error {
	pub code: ErrorCode,
	pub message: String,
	/// What caused it, such as the underlying network error; shown with `--verbose`.
	pub cause: Option<String>,
	pub video_id: Option<String>,
	/// HTTP status code of the failed response.
	pub status: Option<u16>,
}

impl Error {
	pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
		Error { code, message: message.into(), cause: None, video_id: None, status: None }
	}

	pub fn video(mut self, video_id: &str) -> Self {
		self.video_id = Some(video_id.to_string());
		self
	}

	pub fn cause(mut self, cause: impl Into<String>) -> Self {
		self.cause = Some(cause.into());
		self
	}

	pub fn status(mut self, status: u16) -> Self {
		self.status = Some(status);
		self
	}
}

impl fmt::Display for Error {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{} [{}]", self.message, self.code)
	}
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
