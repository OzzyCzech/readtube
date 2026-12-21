//! HTTP for ReadTube: the [`Transport`] the YouTube client sends its requests through, and the
//! real one, built on ureq with rustls and the proxy from the environment.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Largest response ReadTube reads (a watch page is about 1.5 MB).
const MAX_BODY_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
	pub method: String,
	pub url: String,
	pub headers: Vec<(String, String)>,
	pub body: Option<String>,
}

impl Request {
	pub fn header(&self, name: &str) -> Option<&str> {
		self.headers.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
	}
}

#[derive(Debug, Clone, PartialEq)]
pub struct Response {
	pub status: u16,
	pub headers: Vec<(String, String)>,
	/// The body as text, or why reading it failed.
	pub body: Result<String, String>,
}

impl Response {
	pub fn header(&self, name: &str) -> Option<&str> {
		self.headers.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
	}
}

#[derive(Debug, Clone, PartialEq)]
pub enum TransportError {
	/// The request failed at the network level.
	Network(String),
	/// The deadline passed before the response arrived.
	TimedOut,
	/// The abort flag was set before the response arrived.
	Aborted,
}

/// Sends one request. Implementations return when the response is complete, the `deadline`
/// passes or `abort` is set.
pub trait Transport: Sync {
	fn send(
		&self,
		request: &Request,
		deadline: Instant,
		abort: Option<&AtomicBool>,
	) -> Result<Response, TransportError>;
}

/// The real network.
pub struct HttpTransport {
	agent: ureq::Agent,
}

impl HttpTransport {
	/// A transport that uses the proxy the environment names (see [`proxy_from_env`]); `env`
	/// looks up an environment variable.
	pub fn new(env: &dyn Fn(&str) -> Option<String>) -> Self {
		let config = ureq::Agent::config_builder()
			.http_status_as_error(false)
			.proxy(proxy_from_env(env))
			.user_agent(ureq::config::AutoHeaderValue::None)
			.build();
		HttpTransport { agent: ureq::Agent::new_with_config(config) }
	}
}

/// The proxy for HTTPS requests, as Node.js reads it: `HTTPS_PROXY` (or `https_proxy`), skipping
/// the hosts in `NO_PROXY`. `ALL_PROXY` is ignored, as it was in ReadTube 0.6: it often names a
/// SOCKS proxy next to an HTTP one, and ureq, built here without SOCKS support, would then connect
/// directly. A SOCKS URL in `HTTPS_PROXY` means no proxy.
pub fn proxy_from_env(env: &dyn Fn(&str) -> Option<String>) -> Option<ureq::Proxy> {
	let value = |names: &[&str]| names.iter().find_map(|name| env(name).filter(|value| !value.trim().is_empty()));
	let url = value(&["HTTPS_PROXY", "https_proxy"])?;
	let parsed = ureq::Proxy::new(url.trim()).ok()?;
	if !matches!(parsed.protocol(), ureq::ProxyProtocol::Http | ureq::ProxyProtocol::Https) {
		return None;
	}
	let mut builder = ureq::Proxy::builder(parsed.protocol()).host(parsed.host()).port(parsed.port());
	if let Some(username) = parsed.username() {
		builder = builder.username(username);
	}
	if let Some(password) = parsed.password() {
		builder = builder.password(password);
	}
	for entry in value(&["NO_PROXY", "no_proxy"]).unwrap_or_default().split(',') {
		builder = builder.no_proxy(entry.trim());
	}
	builder.build().ok()
}

impl Transport for HttpTransport {
	fn send(
		&self,
		request: &Request,
		deadline: Instant,
		abort: Option<&AtomicBool>,
	) -> Result<Response, TransportError> {
		let remaining = deadline.saturating_duration_since(Instant::now());
		if remaining.is_zero() {
			return Err(TransportError::TimedOut);
		}
		// The request runs on its own thread, so an interrupt or the deadline can end the wait
		// even while the connection hangs.
		let (sender, receiver) = mpsc::channel();
		let agent = self.agent.clone();
		let request = request.clone();
		std::thread::spawn(move || {
			let _ = sender.send(perform(&agent, &request, remaining + Duration::from_secs(1)));
		});
		loop {
			match receiver.recv_timeout(Duration::from_millis(25)) {
				Ok(result) => return result,
				Err(mpsc::RecvTimeoutError::Timeout) => {
					if abort.is_some_and(|abort| abort.load(Ordering::SeqCst)) {
						return Err(TransportError::Aborted);
					}
					if Instant::now() >= deadline {
						return Err(TransportError::TimedOut);
					}
				}
				Err(mpsc::RecvTimeoutError::Disconnected) => {
					return Err(TransportError::Network("the request thread stopped".to_string()));
				}
			}
		}
	}
}

fn perform(agent: &ureq::Agent, request: &Request, timeout: Duration) -> Result<Response, TransportError> {
	let mut builder = ureq::http::Request::builder().method(request.method.as_str()).uri(&request.url);
	for (name, value) in &request.headers {
		builder = builder.header(name, value);
	}
	let result = match &request.body {
		Some(body) => builder.body(body.clone()).map(|r| configure(agent, r, timeout)),
		None => builder.body(()).map(|r| configure(agent, r, timeout)),
	};
	let mut response = result.map_err(|error| TransportError::Network(error.to_string()))?.map_err(|error| {
		TransportError::Network(match error {
			ureq::Error::Timeout(_) => "The operation timed out.".to_string(),
			error => error.to_string(),
		})
	})?;
	let status = response.status().as_u16();
	let headers = response
		.headers()
		.iter()
		.map(|(name, value)| (name.as_str().to_string(), String::from_utf8_lossy(value.as_bytes()).into_owned()))
		.collect();
	let body = response
		.body_mut()
		.with_config()
		.limit(MAX_BODY_BYTES)
		.read_to_vec()
		.map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
		.map_err(|error| error.to_string());
	Ok(Response { status, headers, body })
}

fn configure<B: ureq::AsSendBody>(
	agent: &ureq::Agent,
	request: ureq::http::Request<B>,
	timeout: Duration,
) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
	let mut request = request;
	let config = agent.configure_request(request).timeout_global(Some(timeout)).build();
	request = config;
	agent.run(request)
}

/// Seconds since the Unix epoch of an HTTP date (`Sun, 06 Nov 1994 08:49:37 GMT`).
pub fn parse_http_date(value: &str) -> Option<f64> {
	let parts: Vec<&str> = value.split_whitespace().collect();
	let [_, day, month, year, time, zone] = parts.as_slice() else { return None };
	if *zone != "GMT" {
		return None;
	}
	let day: i64 = day.parse().ok()?;
	let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
		.iter()
		.position(|m| m.eq_ignore_ascii_case(month))? as i64
		+ 1;
	let year: i64 = year.parse().ok()?;
	let clock: Vec<i64> = time.split(':').map(|part| part.parse().ok()).collect::<Option<_>>()?;
	let [hours, minutes, seconds] = clock.as_slice() else { return None };
	// Days from the civil date (Howard Hinnant's algorithm).
	let y = if month <= 2 { year - 1 } else { year };
	let era = y.div_euclid(400);
	let yoe = y - era * 400;
	let mp = (month + 9) % 12;
	let doy = (153 * mp + 2) / 5 + day - 1;
	let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
	let days = era * 146_097 + doe - 719_468;
	Some((days * 86_400 + hours * 3600 + minutes * 60 + seconds) as f64)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn proxy(vars: &[(&str, &str)]) -> Option<ureq::Proxy> {
		let vars: Vec<(String, String)> = vars.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
		proxy_from_env(&|name| vars.iter().find(|(key, _)| key == name).map(|(_, value)| value.clone()))
	}

	#[test]
	fn reads_the_proxy_like_readtube_0_6() {
		assert!(proxy(&[]).is_none());
		// ALL_PROXY is ignored, also when it comes first in ureq's own order.
		assert!(proxy(&[("ALL_PROXY", "socks5h://localhost:1080")]).is_none());
		let sandbox =
			proxy(&[("ALL_PROXY", "socks5h://localhost:1080"), ("HTTPS_PROXY", "http://localhost:3128")]).unwrap();
		assert_eq!((sandbox.host(), sandbox.port()), ("localhost", 3128));
		// HTTP_PROXY is for plain HTTP, which ReadTube never sends.
		let https = proxy(&[("HTTP_PROXY", "http://a:1"), ("https_proxy", "proxy.example:8080")]).unwrap();
		assert_eq!((https.host(), https.port()), ("proxy.example", 8080));
		assert!(proxy(&[("HTTPS_PROXY", " "), ("HTTP_PROXY", "http://a:1")]).is_none());
		let user = proxy(&[("HTTPS_PROXY", "http://us%40er:p%3Ass@proxy:3128")]).unwrap();
		assert_eq!((user.username(), user.password()), (Some("us@er"), Some("p:ss")));
		assert!(proxy(&[("HTTPS_PROXY", "socks5://localhost:1080")]).is_none());
	}

	#[test]
	fn skips_hosts_in_no_proxy() {
		let youtube = "https://www.youtube.com/watch".parse().unwrap();
		let none = proxy(&[("HTTPS_PROXY", "http://p:1")]).unwrap();
		assert!(!none.is_no_proxy(&youtube));
		let skipped = proxy(&[("HTTPS_PROXY", "http://p:1"), ("NO_PROXY", "localhost, .youtube.com")]).unwrap();
		assert!(skipped.is_no_proxy(&youtube));
		let other = proxy(&[("HTTPS_PROXY", "http://p:1"), ("no_proxy", "example.com")]).unwrap();
		assert!(!other.is_no_proxy(&youtube));
	}

	#[test]
	fn parses_http_dates() {
		assert_eq!(parse_http_date("Sun, 06 Nov 1994 08:49:37 GMT"), Some(784_111_777.0));
		assert_eq!(parse_http_date("soon"), None);
	}
}
