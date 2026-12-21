//! The requests of one operation (one video): watch page → API key → player response, then
//! the caption track. Retries, the time limit, cookies and interruption live here; the bytes
//! go through a [`Transport`], so tests can stand in for YouTube.

use super::chapters::parse_chapters;
use super::config::{
	ACCEPT_LANGUAGE, API_KEY_MARKER, CONSENT_FORM_MARKER, CONSENT_VALUE_MARKER, DEFAULT_RETRIES, DEFAULT_TIMEOUT_MS,
	INNERTUBE_CLIENT_NAME, INNERTUBE_CLIENT_VERSION, INNERTUBE_HL, RECAPTCHA_MARKER, RETRY_DELAY_MS, USER_AGENT,
	player_url, watch_url,
};
use crate::error::{Error, ErrorCode, Result};
use crate::http::{Request, Response, Transport, TransportError};
use crate::js::{self, Json};
use crate::types::VideoMetadata;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Options for every operation that talks to YouTube.
#[derive(Clone, Copy)]
pub struct RequestOptions<'a> {
	pub transport: &'a dyn Transport,
	/// Time limit for the whole operation, in milliseconds.
	pub timeout_ms: u64,
	/// Retries for transient network errors and HTTP 5xx responses.
	pub retries: u32,
	/// Delay before the first retry, doubled for each further one.
	pub retry_delay_ms: u64,
	/// Set when the user interrupts (Ctrl+C).
	pub abort: Option<&'a AtomicBool>,
	/// Receives a line for each request (`--verbose`).
	pub log: Option<&'a dyn Fn(&str)>,
}

impl<'a> RequestOptions<'a> {
	pub fn new(transport: &'a dyn Transport) -> Self {
		RequestOptions {
			transport,
			timeout_ms: DEFAULT_TIMEOUT_MS,
			retries: DEFAULT_RETRIES,
			retry_delay_ms: RETRY_DELAY_MS,
			abort: None,
			log: None,
		}
	}
}

/// State shared by the requests of one operation (one video).
pub struct Session<'a> {
	pub video_id: String,
	options: RequestOptions<'a>,
	deadline: Instant,
	cookies: Vec<(String, String)>,
}

impl<'a> Session<'a> {
	pub fn new(video_id: &str, options: RequestOptions<'a>) -> Self {
		Session {
			video_id: video_id.to_string(),
			deadline: Instant::now() + Duration::from_millis(options.timeout_ms),
			options,
			cookies: Vec::new(),
		}
	}

	/// Loads the watch page and the InnerTube player response for the session's video.
	pub fn fetch_player_response(&mut self) -> Result<Value> {
		let html = self.fetch_watch_page()?;
		let api_key = extract_api_key(&html, &self.video_id)?;
		let body = Json::Object(vec![
			(
				"context".into(),
				Json::Object(vec![(
					"client".into(),
					Json::Object(vec![
						("clientName".into(), Json::str(INNERTUBE_CLIENT_NAME)),
						("clientVersion".into(), Json::str(INNERTUBE_CLIENT_VERSION)),
						("hl".into(), Json::str(INNERTUBE_HL)),
					]),
				)]),
			),
			("videoId".into(), Json::str(&self.video_id)),
		]);
		let response = self.request("POST", &player_url(&api_key), Some(body.compact()))?;
		assert_ok(&response, &self.video_id)?;
		let text = self.read_text(response)?;
		parse_player_response(&text, &self.video_id)
	}

	/// Downloads a caption track from an already validated timed text URL.
	pub fn fetch_caption_data(&mut self, url: &str) -> Result<String> {
		let response = self.request("GET", url, None)?;
		assert_ok(&response, &self.video_id)?;
		let body = self.read_text(response)?;
		if js::trim(&body).is_empty() {
			return Err(po_token_error(&self.video_id));
		}
		Ok(body)
	}

	fn fetch_watch_page(&mut self) -> Result<String> {
		let url = watch_url(&self.video_id);
		let html = self.get_text(&url)?;
		if !html.contains(CONSENT_FORM_MARKER) {
			return Ok(html);
		}
		let Some(consent) = consent_value(&html) else {
			return Err(consent_error(&self.video_id));
		};
		self.set_cookie("CONSENT", &format!("YES+{consent}"));
		let html = self.get_text(&url)?;
		if html.contains(CONSENT_FORM_MARKER) {
			return Err(consent_error(&self.video_id));
		}
		Ok(html)
	}

	fn get_text(&mut self, url: &str) -> Result<String> {
		let response = self.request("GET", url, None)?;
		assert_ok(&response, &self.video_id)?;
		self.read_text(response)
	}

	/// Performs one HTTP request with the session's headers, cookies and time limit. Network
	/// errors and HTTP 5xx responses are retried a bounded number of times; every other
	/// response is returned to the caller.
	fn request(&mut self, method: &str, url: &str, body: Option<String>) -> Result<Response> {
		let mut attempt = 0;
		loop {
			self.check_interrupted(None)?;
			let mut headers = vec![
				("Accept-Language".to_string(), ACCEPT_LANGUAGE.to_string()),
				("User-Agent".to_string(), USER_AGENT.to_string()),
			];
			if body.is_some() {
				headers.push(("Content-Type".to_string(), "application/json".to_string()));
			}
			if !self.cookies.is_empty() {
				let cookie =
					self.cookies.iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>().join("; ");
				headers.push(("Cookie".to_string(), cookie));
			}
			let request = Request { method: method.to_string(), url: url.to_string(), headers, body: body.clone() };

			let started = Instant::now();
			let result = self.options.transport.send(&request, self.deadline, self.options.abort);
			self.log_request(&request, &result, started);
			let response = match result {
				Ok(response) => response,
				Err(TransportError::Aborted) => return Err(self.aborted(None)),
				Err(TransportError::TimedOut) => return Err(self.timed_out(None)),
				Err(TransportError::Network(cause)) => {
					self.check_interrupted(Some(&cause))?;
					if attempt < self.options.retries {
						self.sleep(self.options.retry_delay_ms << attempt)?;
						attempt += 1;
						continue;
					}
					return Err(Error::new(ErrorCode::NetworkError, format!("Request to YouTube failed: {cause}"))
						.video(&self.video_id)
						.cause(cause));
				}
			};

			self.store_cookies(&response);
			if response.status >= 500 && attempt < self.options.retries {
				self.sleep(self.options.retry_delay_ms << attempt)?;
				attempt += 1;
				continue;
			}
			return Ok(response);
		}
	}

	fn log_request(&self, request: &Request, result: &std::result::Result<Response, TransportError>, started: Instant) {
		let Some(log) = self.options.log else { return };
		let without_query = request.url.split(['?', '#']).next().unwrap_or(&request.url);
		let label = format!("{} {}", request.method, without_query);
		let ms = started.elapsed().as_millis();
		match result {
			Ok(response) => log(&format!("{label} → {} ({ms} ms)", response.status)),
			Err(TransportError::Network(cause)) => log(&format!("{label} → failed: {cause}")),
			Err(TransportError::Aborted) => log(&format!("{label} → failed: The operation was aborted.")),
			Err(TransportError::TimedOut) => log(&format!("{label} → failed: The operation timed out.")),
		}
	}

	fn read_text(&self, response: Response) -> Result<String> {
		response.body.map_err(|cause| {
			Error::new(ErrorCode::NetworkError, format!("Reading the YouTube response failed: {cause}"))
				.video(&self.video_id)
				.cause(cause)
		})
	}

	fn set_cookie(&mut self, name: &str, value: &str) {
		match self.cookies.iter_mut().find(|(key, _)| key == name) {
			Some(entry) => entry.1 = value.to_string(),
			None => self.cookies.push((name.to_string(), value.to_string())),
		}
	}

	fn store_cookies(&mut self, response: &Response) {
		for (name, value) in &response.headers {
			if !name.eq_ignore_ascii_case("set-cookie") {
				continue;
			}
			let pair = value.split(';').next().unwrap_or("");
			if let Some(separator) = pair.find('=')
				&& separator > 0
			{
				let name = js::trim(&pair[..separator]).to_string();
				let value = js::trim(&pair[separator + 1..]).to_string();
				self.set_cookie(&name, &value);
			}
		}
	}

	fn check_interrupted(&self, cause: Option<&str>) -> Result<()> {
		if self.options.abort.is_some_and(|abort| abort.load(Ordering::SeqCst)) {
			return Err(self.aborted(cause));
		}
		if Instant::now() >= self.deadline {
			return Err(self.timed_out(cause));
		}
		Ok(())
	}

	fn aborted(&self, cause: Option<&str>) -> Error {
		Error::new(ErrorCode::Aborted, "The operation was aborted.")
			.video(&self.video_id)
			.cause(cause.unwrap_or("Interrupted"))
	}

	fn timed_out(&self, cause: Option<&str>) -> Error {
		Error::new(ErrorCode::Timeout, format!("The operation timed out after {} ms.", self.options.timeout_ms))
			.video(&self.video_id)
			.cause(cause.unwrap_or("The operation timed out."))
	}

	/// Waits before a retry; the time limit and an interrupt end the wait.
	fn sleep(&self, ms: u64) -> Result<()> {
		let until = Instant::now() + Duration::from_millis(ms);
		loop {
			self.check_interrupted(None)?;
			let now = Instant::now();
			if now >= until {
				return Ok(());
			}
			std::thread::sleep((until - now).min(Duration::from_millis(50)));
		}
	}
}

/// `/"INNERTUBE_API_KEY":\s*"([A-Za-z0-9_-]+)"/`
pub fn extract_api_key(html: &str, video_id: &str) -> Result<String> {
	let mut from = 0;
	while let Some(offset) = html[from..].find(API_KEY_MARKER) {
		let after = &html[from + offset + API_KEY_MARKER.len()..];
		let value = after.trim_start_matches(js::is_space);
		if let Some(value) = value.strip_prefix('"') {
			let len = value.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-').count();
			if len > 0 && value.as_bytes().get(len) == Some(&b'"') {
				return Ok(value[..len].to_string());
			}
		}
		from += offset + 1;
	}
	if html.contains(RECAPTCHA_MARKER) {
		return Err(ip_blocked_error(video_id, "YouTube asked for a CAPTCHA."));
	}
	Err(Error::new(
		ErrorCode::ApiChanged,
		"Could not find the InnerTube API key on the YouTube watch page. YouTube may have changed its page structure.",
	)
	.video(video_id))
}

/// `/name="v" value="([^"]*)"/`
fn consent_value(html: &str) -> Option<&str> {
	let start = html.find(CONSENT_VALUE_MARKER)? + CONSENT_VALUE_MARKER.len();
	let len = html[start..].find('"')?;
	Some(&html[start..start + len])
}

pub fn parse_player_response(body: &str, video_id: &str) -> Result<Value> {
	if js::trim(body).is_empty() {
		return Err(
			Error::new(ErrorCode::InvalidResponse, "YouTube returned an empty player response.").video(video_id)
		);
	}
	let data: Value = serde_json::from_str(body).map_err(|cause| {
		Error::new(ErrorCode::InvalidResponse, "YouTube returned a player response that is not valid JSON.")
			.video(video_id)
			.cause(cause.to_string())
	})?;
	if !data.is_object() {
		return Err(
			Error::new(ErrorCode::InvalidResponse, "YouTube returned an unexpected player response.").video(video_id)
		);
	}
	let is_object = |key: &str| data.get(key).is_some_and(Value::is_object);
	if !is_object("playabilityStatus") && !is_object("videoDetails") {
		return Err(Error::new(
			ErrorCode::ApiChanged,
			"The player response has neither playability status nor video details. YouTube may have changed its API.",
		)
		.video(video_id));
	}
	Ok(data)
}

/// Fails with a specific error when YouTube reports that the video cannot be played.
pub fn assert_playable(player: &Value, video_id: &str) -> Result<()> {
	let playability = player.get("playabilityStatus").filter(|p| p.is_object());
	let Some(status) = playability.and_then(|p| p.get("status")).and_then(Value::as_str) else {
		return Ok(());
	};
	if status == "OK" {
		return Ok(());
	}
	let reason = playability.and_then(|p| p.get("reason")).and_then(Value::as_str).unwrap_or("");
	let mut details: Vec<String> = Vec::new();
	if !reason.is_empty() {
		details.push(reason.to_string());
	}
	details.extend(subreasons(playability.and_then(|p| p.get("errorScreen"))));
	let details = details.join(" ");

	let lower = reason.to_lowercase();
	if lower.contains("not a bot") {
		return Err(ip_blocked_error(video_id, &format!("YouTube responded: \"{reason}\".")));
	}
	if status == "AGE_CHECK_REQUIRED"
		|| status == "AGE_VERIFICATION_REQUIRED"
		|| ["inappropriate for some users", "confirm your age", "age-restricted"].iter().any(|s| lower.contains(s))
	{
		return Err(Error::new(
			ErrorCode::AgeRestricted,
			"This video is age-restricted. YouTube only serves it to signed-in users, and ReadTube does not sign in.",
		)
		.video(video_id));
	}
	let message = if details.is_empty() {
		format!("The video is unavailable (status {status}).")
	} else {
		format!("The video is unavailable: {details}")
	};
	Err(Error::new(ErrorCode::VideoUnavailable, message).video(video_id))
}

pub fn extract_metadata(video_id: &str, player: &Value) -> VideoMetadata {
	let mut metadata = VideoMetadata { id: video_id.to_string(), url: watch_url(video_id), ..Default::default() };
	let Some(details) = player.get("videoDetails").filter(|d| d.is_object()) else {
		return metadata;
	};
	let non_empty =
		|key: &str| details.get(key).and_then(Value::as_str).filter(|s| !js::trim(s).is_empty()).map(str::to_string);
	metadata.title = non_empty("title");
	metadata.author = non_empty("author");
	metadata.channel_id = non_empty("channelId");
	if let Some(Value::String(length)) = details.get("lengthSeconds") {
		let duration = js::number(length);
		if duration.is_finite() && duration > 0.0 {
			metadata.duration = Some(duration);
		}
	}
	metadata.thumbnail = largest_thumbnail(details.get("thumbnail"));
	if let Some(description) = non_empty("shortDescription") {
		metadata.chapters = parse_chapters(&description, metadata.duration);
		metadata.description = Some(description);
	}
	metadata
}

fn subreasons(error_screen: Option<&Value>) -> Vec<String> {
	let subreason = error_screen
		.filter(|e| e.is_object())
		.and_then(|e| e.get("playerErrorMessageRenderer"))
		.filter(|r| r.is_object())
		.and_then(|r| r.get("subreason"))
		.filter(|s| s.is_object());
	match subreason {
		Some(subreason) => text_of(Some(subreason)).split('\n').filter(|s| !s.is_empty()).map(str::to_string).collect(),
		None => Vec::new(),
	}
}

/// Reads YouTube's `{ simpleText }` or `{ runs: [{ text }] }` text objects.
pub fn text_of(value: Option<&Value>) -> String {
	let Some(value) = value.filter(|v| v.is_object()) else { return String::new() };
	if let Some(text) = value.get("simpleText").and_then(Value::as_str) {
		return text.to_string();
	}
	if let Some(runs) = value.get("runs").and_then(Value::as_array) {
		return runs
			.iter()
			.map(|run| run.get("text").and_then(Value::as_str).filter(|_| run.is_object()).unwrap_or(""))
			.collect();
	}
	String::new()
}

fn largest_thumbnail(value: Option<&Value>) -> Option<String> {
	let list = value.filter(|v| v.is_object())?.get("thumbnails")?.as_array()?;
	let mut best: Option<(&str, f64)> = None;
	for item in list {
		let Some(url) = item.get("url").and_then(Value::as_str).filter(|_| item.is_object()) else { continue };
		let width = item.get("width").and_then(Value::as_f64).unwrap_or(0.0);
		if best.is_none_or(|(_, best_width)| width >= best_width) {
			best = Some((url, width));
		}
	}
	best.map(|(url, _)| url.to_string())
}

fn assert_ok(response: &Response, video_id: &str) -> Result<()> {
	if (200..300).contains(&response.status) {
		return Ok(());
	}
	if response.status == 429 {
		let retry_after = response.header("retry-after").and_then(parse_retry_after);
		let wait = match retry_after {
			Some(seconds) => format!(" (Retry-After: {} s).", js::format_number(seconds)),
			None => ".".to_string(),
		};
		return Err(Error::new(
			ErrorCode::RateLimited,
			format!(
				"YouTube is rate limiting requests from this IP address (HTTP 429). Wait before trying again{wait}"
			),
		)
		.video(video_id)
		.status(429));
	}
	Err(Error::new(ErrorCode::NetworkError, format!("YouTube responded with HTTP {}.", response.status))
		.video(video_id)
		.status(response.status))
}

/// Seconds from a `Retry-After` header: a number, or an HTTP date.
fn parse_retry_after(value: &str) -> Option<f64> {
	let seconds = js::number(value);
	if seconds.is_finite() && seconds >= 0.0 {
		return Some(seconds);
	}
	let date = crate::http::parse_http_date(value)?;
	let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs_f64();
	Some(js::non_negative((date - now).ceil()))
}

fn ip_blocked_error(video_id: &str, detail: &str) -> Error {
	Error::new(
		ErrorCode::IpBlocked,
		format!(
			"YouTube is blocking requests from this IP address. {detail} This is common for cloud and datacenter IPs \
			 or after many requests. Try again later or from another network; ReadTube does not bypass YouTube's bot \
			 protection."
		),
	)
	.video(video_id)
}

fn consent_error(video_id: &str) -> Error {
	Error::new(
		ErrorCode::ConsentRequired,
		"YouTube showed a cookie consent page that ReadTube could not accept automatically.",
	)
	.video(video_id)
}

pub fn po_token_error(video_id: &str) -> Error {
	Error::new(
		ErrorCode::PoTokenRequired,
		"YouTube only serves this caption track with a Proof of Origin (PO) token, which ReadTube does not \
		 generate. YouTube's API may have changed; check for a newer ReadTube version.",
	)
	.video(video_id)
}
