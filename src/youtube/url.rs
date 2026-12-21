//! The part of the WHATWG URL standard ReadTube needs: parsing `http(s)` URLs (absolute or
//! relative to YouTube), their query parameters, and serializing them back.
//!
//! ReadTube validates user-supplied URLs and the caption URLs in YouTube's responses with it,
//! so it follows the standard where it matters for that: hosts are lowercased and
//! percent-decoded, default ports are dropped, backslashes count as slashes, dot segments are
//! resolved, and query parameters are read and written as `application/x-www-form-urlencoded`.

use std::fmt::Write as _;

#[derive(Debug, Clone, PartialEq)]
pub struct Url {
	/// Lowercase scheme without the colon.
	pub scheme: String,
	pub username: String,
	pub password: String,
	/// Lowercase host (empty for URLs without one).
	pub host: String,
	/// The port, unless it is the scheme's default.
	pub port: Option<u16>,
	/// Serialized path, e.g. `/watch`.
	pub path: String,
	/// Serialized query without the `?`.
	pub query: Option<String>,
	pub fragment: Option<String>,
	/// Schemes with an authority (http, https, ws, wss, ftp).
	special: bool,
}

fn default_port(scheme: &str) -> Option<u16> {
	match scheme {
		"http" | "ws" => Some(80),
		"https" | "wss" => Some(443),
		"ftp" => Some(21),
		_ => None,
	}
}

fn is_special(scheme: &str) -> bool {
	matches!(scheme, "http" | "https" | "ws" | "wss" | "ftp" | "file")
}

impl Url {
	/// Parses an absolute URL, or one relative to `base`. `None` when it is not a valid URL.
	pub fn parse(input: &str, base: Option<&Url>) -> Option<Url> {
		let trimmed = input.trim_matches(|c: char| c <= ' ');
		let cleaned: String = trimmed.chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect();
		let input = cleaned.as_str();

		if let Some((scheme, rest)) = split_scheme(input) {
			if !is_special(&scheme) {
				return Some(opaque(scheme, rest));
			}
			if scheme == "file" {
				let mut url = opaque(scheme, rest.trim_start_matches(['/', '\\']));
				url.path = format!("/{}", url.path);
				url.special = true;
				return Some(url);
			}
			if let Some(base) = base
				&& base.scheme == scheme
				&& !rest.starts_with(['/', '\\'])
			{
				return relative(rest, base);
			}
			return authority_url(scheme, rest.trim_start_matches(['/', '\\']));
		}
		relative(input, base?)
	}

	/// `url.origin`: scheme, host and port; `"null"` for schemes without an origin.
	pub fn origin(&self) -> String {
		if self.special && self.scheme != "file" {
			let port = self.port.map(|port| format!(":{port}")).unwrap_or_default();
			format!("{}://{}{}", self.scheme, self.host, port)
		} else {
			"null".to_string()
		}
	}

	/// `url.href`.
	pub fn href(&self) -> String {
		let mut out = format!("{}:", self.scheme);
		if self.special {
			out.push_str("//");
			if !self.username.is_empty() || !self.password.is_empty() {
				out.push_str(&self.username);
				if !self.password.is_empty() {
					out.push(':');
					out.push_str(&self.password);
				}
				out.push('@');
			}
			out.push_str(&self.host);
			if let Some(port) = self.port {
				let _ = write!(out, ":{port}");
			}
		}
		out.push_str(&self.path);
		if let Some(query) = &self.query {
			out.push('?');
			out.push_str(query);
		}
		if let Some(fragment) = &self.fragment {
			out.push('#');
			out.push_str(fragment);
		}
		out
	}

	/// `url.searchParams` as name/value pairs, in order.
	pub fn query_pairs(&self) -> Vec<(String, String)> {
		self.query.as_deref().map(parse_urlencoded).unwrap_or_default()
	}

	/// `url.searchParams.get(name)`.
	pub fn query_param(&self, name: &str) -> Option<String> {
		self.query_pairs().into_iter().find(|(key, _)| key == name).map(|(_, value)| value)
	}

	/// `url.searchParams.set(name, value)`: replaces the first parameter of that name and
	/// removes the others, or appends one. The whole query is serialized again.
	pub fn set_query_param(&mut self, name: &str, value: &str) {
		let mut pairs = self.query_pairs();
		let mut found = false;
		pairs.retain_mut(|(key, current)| {
			if key != name {
				return true;
			}
			if found {
				return false;
			}
			found = true;
			*current = value.to_string();
			true
		});
		if !found {
			pairs.push((name.to_string(), value.to_string()));
		}
		let serialized = serialize_urlencoded(&pairs);
		self.query = if serialized.is_empty() { None } else { Some(serialized) };
	}
}

/// The scheme of an absolute URL (lowercase) and the rest after the colon.
fn split_scheme(input: &str) -> Option<(String, &str)> {
	let colon = input.find(':')?;
	let scheme = &input[..colon];
	let mut chars = scheme.chars();
	let first = chars.next()?;
	if !first.is_ascii_alphabetic() || !chars.all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) {
		return None;
	}
	Some((scheme.to_ascii_lowercase(), &input[colon + 1..]))
}

fn opaque(scheme: String, rest: &str) -> Url {
	let (rest, fragment) = split_once_opt(rest, '#');
	let (path, query) = split_once_opt(rest, '?');
	Url {
		scheme,
		username: String::new(),
		password: String::new(),
		host: String::new(),
		port: None,
		path: percent_encode(path, |b| !(0x20..=0x7e).contains(&b)),
		query: query.map(|q| percent_encode(q, |b| is_query_byte_encoded(b, false))),
		fragment: fragment.map(|f| percent_encode(f, is_fragment_byte_encoded)),
		special: false,
	}
}

fn split_once_opt(s: &str, separator: char) -> (&str, Option<&str>) {
	match s.split_once(separator) {
		Some((head, tail)) => (head, Some(tail)),
		None => (s, None),
	}
}

/// A special URL after `scheme:` and its slashes: authority, path, query and fragment.
fn authority_url(scheme: String, rest: &str) -> Option<Url> {
	let end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
	let (authority, tail) = rest.split_at(end);
	let (userinfo, hostport) = match authority.rfind('@') {
		Some(at) => (Some(&authority[..at]), &authority[at + 1..]),
		None => (None, authority),
	};
	let (username, password) = match userinfo {
		Some(info) => {
			let (user, pass) = split_once_opt(info, ':');
			(
				percent_encode(user, is_userinfo_byte_encoded),
				pass.map(|p| percent_encode(p, is_userinfo_byte_encoded)).unwrap_or_default(),
			)
		}
		None => (String::new(), String::new()),
	};
	let (host, port) = split_host_port(hostport)?;
	let host = parse_host(host)?;
	let port = match port {
		None | Some("") => None,
		Some(digits) => {
			if !digits.bytes().all(|b| b.is_ascii_digit()) {
				return None;
			}
			let value: u32 = digits.trim_start_matches('0').parse().unwrap_or(0);
			if digits.len() > 5 && digits.trim_start_matches('0').len() > 5 || value > 65535 {
				return None;
			}
			let value = value as u16;
			if Some(value) == default_port(&scheme) { None } else { Some(value) }
		}
	};
	let mut url = Url {
		scheme,
		username,
		password,
		host,
		port,
		path: "/".to_string(),
		query: None,
		fragment: None,
		special: true,
	};
	set_path_query_fragment(&mut url, tail, &[]);
	Some(url)
}

fn split_host_port(hostport: &str) -> Option<(&str, Option<&str>)> {
	if hostport.starts_with('[') {
		let close = hostport.find(']')?;
		let host = &hostport[..=close];
		let after = &hostport[close + 1..];
		return match after.strip_prefix(':') {
			Some(port) => Some((host, Some(port))),
			None if after.is_empty() => Some((host, None)),
			None => None,
		};
	}
	Some(match hostport.split_once(':') {
		Some((host, port)) => (host, Some(port)),
		None => (hostport, None),
	})
}

/// Percent-decodes and lowercases a host; `None` when it is empty or has forbidden characters.
fn parse_host(host: &str) -> Option<String> {
	if host.is_empty() {
		return None;
	}
	if host.starts_with('[') {
		let inner = &host[1..host.len() - 1];
		if inner.is_empty() || !inner.chars().all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.') {
			return None;
		}
		return Some(host.to_ascii_lowercase());
	}
	let decoded = String::from_utf8_lossy(&percent_decode(host)).into_owned();
	// The subset of IDNA mapping that can turn a host into an ASCII one: full-width forms and
	// ideographic full stops.
	let mapped: String = decoded
		.chars()
		.map(|c| match c {
			'\u{3002}' | '\u{FF0E}' | '\u{FF61}' => '.',
			'\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
			c => c,
		})
		.collect();
	let lower = mapped.to_lowercase();
	if lower.is_empty() || lower.chars().any(|c| c <= ' ' || c == '\u{7f}' || "#%/:<>?@[\\]^|".contains(c)) {
		return None;
	}
	Some(lower)
}

/// Resolves a relative reference against a special base URL.
fn relative(input: &str, base: &Url) -> Option<Url> {
	if !base.special {
		return None;
	}
	let mut chars = input.chars();
	let first = chars.next();
	let second = chars.next();
	let is_slash = |c: Option<char>| matches!(c, Some('/') | Some('\\'));
	if is_slash(first) && is_slash(second) {
		return authority_url(base.scheme.clone(), input.trim_start_matches(['/', '\\']));
	}
	let mut url = base.clone();
	url.fragment = None;
	if input.is_empty() {
		return Some(url);
	}
	if let Some(fragment) = input.strip_prefix('#') {
		url.fragment = Some(percent_encode(fragment, is_fragment_byte_encoded));
		return Some(url);
	}
	if input.starts_with('?') {
		let path = url.path.clone();
		url.path = String::new();
		set_path_query_fragment(&mut url, input, &[]);
		url.path = path;
		return Some(url);
	}
	url.query = None;
	if is_slash(first) {
		set_path_query_fragment(&mut url, input, &[]);
	} else {
		// Merge: the base path without its last segment.
		let mut segments: Vec<String> = base.path.split('/').skip(1).map(str::to_string).collect();
		segments.pop();
		set_path_query_fragment(&mut url, &format!("/{input}"), &segments);
	}
	Some(url)
}

/// Parses `/path?query#fragment` (any part may be missing) into the URL, starting from the
/// given path segments.
fn set_path_query_fragment(url: &mut Url, tail: &str, start: &[String]) {
	let (rest, fragment) = split_once_opt(tail, '#');
	let (path, query) = split_once_opt(rest, '?');
	let mut segments: Vec<String> = start.to_vec();
	if !path.is_empty() {
		let parts: Vec<&str> = path.split(['/', '\\']).skip(1).collect();
		let last_index = parts.len().saturating_sub(1);
		for (index, part) in parts.iter().enumerate() {
			let is_last = index == last_index;
			match part.to_ascii_lowercase().as_str() {
				"." | "%2e" => {
					if is_last {
						segments.push(String::new());
					}
				}
				".." | ".%2e" | "%2e." | "%2e%2e" => {
					segments.pop();
					if is_last {
						segments.push(String::new());
					}
				}
				_ => segments.push(percent_encode(part, is_path_byte_encoded)),
			}
		}
	}
	url.path = if segments.is_empty() && path.is_empty() && start.is_empty() {
		"/".to_string()
	} else {
		format!("/{}", segments.join("/"))
	};
	url.query = query.map(|q| percent_encode(q, |b| is_query_byte_encoded(b, true)));
	url.fragment = fragment.map(|f| percent_encode(f, is_fragment_byte_encoded));
}

fn is_c0_encoded(b: u8) -> bool {
	!(0x20..=0x7e).contains(&b)
}

fn is_fragment_byte_encoded(b: u8) -> bool {
	is_c0_encoded(b) || matches!(b, b' ' | b'"' | b'<' | b'>' | b'`')
}

fn is_query_byte_encoded(b: u8, special: bool) -> bool {
	is_c0_encoded(b) || matches!(b, b' ' | b'"' | b'#' | b'<' | b'>') || (special && b == b'\'')
}

fn is_path_byte_encoded(b: u8) -> bool {
	is_query_byte_encoded(b, false) || matches!(b, b'?' | b'^' | b'`' | b'{' | b'}')
}

fn is_userinfo_byte_encoded(b: u8) -> bool {
	is_path_byte_encoded(b) || matches!(b, b'/' | b':' | b';' | b'=' | b'@' | b'[' | b'\\' | b']' | b'|')
}

fn percent_encode(s: &str, encode: impl Fn(u8) -> bool) -> String {
	let mut out = String::with_capacity(s.len());
	for &b in s.as_bytes() {
		if encode(b) {
			let _ = write!(out, "%{b:02X}");
		} else {
			out.push(b as char);
		}
	}
	out
}

fn percent_decode(s: &str) -> Vec<u8> {
	let bytes = s.as_bytes();
	let mut out = Vec::with_capacity(bytes.len());
	let mut i = 0;
	while i < bytes.len() {
		if bytes[i] == b'%'
			&& i + 2 < bytes.len()
			&& let (Some(high), Some(low)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
		{
			out.push(high * 16 + low);
			i += 3;
			continue;
		}
		out.push(bytes[i]);
		i += 1;
	}
	out
}

fn hex(b: u8) -> Option<u8> {
	(b as char).to_digit(16).map(|d| d as u8)
}

/// The `application/x-www-form-urlencoded` parser.
pub fn parse_urlencoded(query: &str) -> Vec<(String, String)> {
	query
		.split('&')
		.filter(|part| !part.is_empty())
		.map(|part| {
			let (name, value) = split_once_opt(part, '=');
			let decode = |s: &str| String::from_utf8_lossy(&percent_decode(&s.replace('+', " "))).into_owned();
			(decode(name), decode(value.unwrap_or("")))
		})
		.collect()
}

/// The `application/x-www-form-urlencoded` serializer.
pub fn serialize_urlencoded(pairs: &[(String, String)]) -> String {
	let encode = |s: &str| {
		let mut out = String::new();
		for &b in s.as_bytes() {
			match b {
				b'*' | b'-' | b'.' | b'_' | b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' => out.push(b as char),
				b' ' => out.push('+'),
				_ => {
					let _ = write!(out, "%{b:02X}");
				}
			}
		}
		out
	};
	pairs.iter().map(|(name, value)| format!("{}={}", encode(name), encode(value))).collect::<Vec<_>>().join("&")
}

#[cfg(test)]
mod tests {
	use super::*;

	fn href(input: &str) -> Option<String> {
		Url::parse(input, None).map(|url| url.href())
	}

	#[test]
	fn parses_and_serializes() {
		assert_eq!(href("https://WWW.YouTube.com:443/watch?v=x#t"), Some("https://www.youtube.com/watch?v=x#t".into()));
		assert_eq!(href("https://www.youtube.com\\a\\..\\b/./c"), Some("https://www.youtube.com/b/c".into()));
		assert_eq!(href("https:////www.youtube.com"), Some("https://www.youtube.com/".into()));
		assert_eq!(href("https://@www.youtube.com/"), Some("https://www.youtube.com/".into()));
		assert_eq!(href("https://u:p@www.youtube.com/"), Some("https://u:p@www.youtube.com/".into()));
		assert_eq!(href("https://www.%79outube.com/"), Some("https://www.youtube.com/".into()));
		assert_eq!(href("http://[invalid"), None);
		assert_eq!(href("https://www.youtube.com:8x/"), None);
		assert_eq!(href("https://www.youtube.com:99999/"), None);
		assert_eq!(href("https:///"), None);
	}

	#[test]
	fn resolves_relative_urls() {
		let base = Url::parse("https://www.youtube.com", None).unwrap();
		let resolve = |input: &str| Url::parse(input, Some(&base)).map(|url| url.href());
		assert_eq!(resolve("/api/timedtext?x=1"), Some("https://www.youtube.com/api/timedtext?x=1".into()));
		assert_eq!(resolve("api/timedtext"), Some("https://www.youtube.com/api/timedtext".into()));
		assert_eq!(resolve("//evil.com/x"), Some("https://evil.com/x".into()));
	}

	#[test]
	fn query_parameters() {
		let mut url = Url::parse("https://x.com/p?a=1&fmt=srv3&b=%E2%9C%93&c=a+b%20c&fmt=x&d=,", None).unwrap();
		assert_eq!(url.query_param("b").as_deref(), Some("✓"));
		assert_eq!(url.query_param("c").as_deref(), Some("a b c"));
		url.set_query_param("fmt", "json3");
		assert_eq!(url.href(), "https://x.com/p?a=1&fmt=json3&b=%E2%9C%93&c=a+b+c&d=%2C");
	}
}
