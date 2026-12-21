//! JavaScript semantics that ReadTube's output depends on.
//!
//! ReadTube 0.6 was written in TypeScript, and its output is the contract: the same video must
//! produce the same bytes. These helpers reproduce the few JavaScript rules that differ from
//! Rust's: what `\s` and `trim()` treat as whitespace, string lengths in UTF-16 code units,
//! `Number()` parsing, number formatting and `JSON.stringify`.

use std::fmt::Write as _;

/// Whitespace as JavaScript's `\s` and `String.prototype.trim` define it (WhiteSpace and
/// LineTerminator). Unlike `char::is_whitespace`, it includes U+FEFF and excludes U+0085.
pub fn is_space(c: char) -> bool {
	matches!(
		c,
		'\t' | '\n' | '\u{000B}' | '\u{000C}' | '\r' | ' ' | '\u{00A0}' | '\u{1680}' | '\u{2000}'
			..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}'
	)
}

/// Line terminators, which `.` in a JavaScript regular expression does not match.
pub fn is_line_terminator(c: char) -> bool {
	matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `String.prototype.trim`.
pub fn trim(s: &str) -> &str {
	s.trim_matches(is_space)
}

/// `String.prototype.trimEnd`.
pub fn trim_end(s: &str) -> &str {
	s.trim_end_matches(is_space)
}

/// `.replace(/\s+/g, " ")`.
pub fn collapse_spaces(s: &str) -> String {
	let mut out = String::with_capacity(s.len());
	let mut in_space = false;
	for c in s.chars() {
		if is_space(c) {
			if !in_space {
				out.push(' ');
				in_space = true;
			}
		} else {
			out.push(c);
			in_space = false;
		}
	}
	out
}

/// `String.prototype.length`: UTF-16 code units.
pub fn utf16_len(s: &str) -> usize {
	s.chars().map(char::len_utf16).sum()
}

/// `value.slice(0, max)` in UTF-16 code units. A surrogate pair cut in half becomes U+FFFD,
/// which is what the lone surrogate turns into when JavaScript writes the string out.
pub fn slice_utf16(s: &str, max: usize) -> String {
	let mut out = String::new();
	let mut units = 0;
	for c in s.chars() {
		let width = c.len_utf16();
		if units + width > max {
			if units < max {
				out.push('\u{FFFD}');
			}
			break;
		}
		out.push(c);
		units += width;
	}
	out
}

/// `String.prototype.padEnd` with spaces, in UTF-16 code units.
pub fn pad_end(s: &str, width: usize) -> String {
	let len = utf16_len(s);
	let mut out = s.to_string();
	for _ in len..width {
		out.push(' ');
	}
	out
}

/// `Number(string)`: whitespace is trimmed, the empty string is 0, `0x`, `0o` and `0b`
/// prefixes are integers, `Infinity` is infinite, anything else not a decimal literal is NaN.
pub fn number(s: &str) -> f64 {
	let s = trim(s);
	if s.is_empty() {
		return 0.0;
	}
	let lower = s.to_ascii_lowercase();
	for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
		if let Some(digits) = lower.strip_prefix(prefix) {
			if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
				return f64::NAN;
			}
			return digits
				.chars()
				.fold(0.0, |acc, c| acc * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0)));
		}
	}
	let (sign, unsigned) = match s.as_bytes()[0] {
		b'+' => (1.0, &s[1..]),
		b'-' => (-1.0, &s[1..]),
		_ => (1.0, s),
	};
	if unsigned == "Infinity" {
		return sign * f64::INFINITY;
	}
	if !is_decimal_literal(unsigned) {
		return f64::NAN;
	}
	unsigned.parse::<f64>().map_or(f64::NAN, |value| sign * value)
}

/// `StrUnsignedDecimalLiteral`: digits with an optional fraction and exponent.
fn is_decimal_literal(s: &str) -> bool {
	let bytes = s.as_bytes();
	let mut i = 0;
	let int_start = i;
	while i < bytes.len() && bytes[i].is_ascii_digit() {
		i += 1;
	}
	let int_digits = i - int_start;
	let mut frac_digits = 0;
	if i < bytes.len() && bytes[i] == b'.' {
		i += 1;
		let frac_start = i;
		while i < bytes.len() && bytes[i].is_ascii_digit() {
			i += 1;
		}
		frac_digits = i - frac_start;
	}
	if int_digits == 0 && frac_digits == 0 {
		return false;
	}
	if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
		i += 1;
		if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
			i += 1;
		}
		let exp_start = i;
		while i < bytes.len() && bytes[i].is_ascii_digit() {
			i += 1;
		}
		if i == exp_start {
			return false;
		}
	}
	i == bytes.len()
}

/// `Math.round`: halves round up, towards positive infinity.
pub fn round(x: f64) -> f64 {
	if !x.is_finite() {
		return x;
	}
	let floor = x.floor();
	if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `Math.max(0, x)` for finite numbers; also turns -0 into 0.
pub fn non_negative(x: f64) -> f64 {
	if x > 0.0 { x } else { 0.0 }
}

/// `Number.prototype.toString()` (and the number format of `JSON.stringify`, which writes
/// `null` for non-finite numbers).
pub fn format_number(x: f64) -> String {
	if x.is_nan() {
		return "NaN".to_string();
	}
	if x.is_infinite() {
		return if x > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
	}
	if x == 0.0 {
		return "0".to_string();
	}
	let sign = if x < 0.0 { "-" } else { "" };
	// Rust's `{:e}` prints the shortest digits that round-trip, as JavaScript does.
	let scientific = format!("{:e}", x.abs());
	let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
	let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
	let k = digits.len() as i32;
	// value = 0.d1d2…dk × 10^n
	let n = exponent.parse::<i32>().unwrap_or(0) + 1;
	let body = if k <= n && n <= 21 {
		format!("{digits}{}", "0".repeat((n - k) as usize))
	} else if 0 < n && n <= 21 {
		format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
	} else if -6 < n && n <= 0 {
		format!("0.{}{digits}", "0".repeat((-n) as usize))
	} else {
		let e = n - 1;
		let exp = if e >= 0 { format!("+{e}") } else { e.to_string() };
		if k == 1 { format!("{digits}e{exp}") } else { format!("{}.{}e{exp}", &digits[..1], &digits[1..]) }
	};
	format!("{sign}{body}")
}

/// A JSON value with ordered object keys, serialized exactly as `JSON.stringify` does.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
	Null,
	Bool(bool),
	Number(f64),
	String(String),
	Array(Vec<Json>),
	Object(Vec<(String, Json)>),
}

impl Json {
	pub fn str(value: &str) -> Json {
		Json::String(value.to_string())
	}

	/// `JSON.stringify(value)`.
	pub fn compact(&self) -> String {
		let mut out = String::new();
		self.write(&mut out, None, 0);
		out
	}

	/// `JSON.stringify(value, null, 2)`.
	pub fn pretty(&self) -> String {
		let mut out = String::new();
		self.write(&mut out, Some(2), 0);
		out
	}

	fn write(&self, out: &mut String, indent: Option<usize>, depth: usize) {
		match self {
			Json::Null => out.push_str("null"),
			Json::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
			Json::Number(value) => {
				if value.is_finite() {
					out.push_str(&format_number(*value));
				} else {
					out.push_str("null");
				}
			}
			Json::String(value) => write_string(out, value),
			Json::Array(items) => {
				if items.is_empty() {
					out.push_str("[]");
					return;
				}
				out.push('[');
				for (index, item) in items.iter().enumerate() {
					if index > 0 {
						out.push(',');
					}
					newline(out, indent, depth + 1);
					item.write(out, indent, depth + 1);
				}
				newline(out, indent, depth);
				out.push(']');
			}
			Json::Object(entries) => {
				if entries.is_empty() {
					out.push_str("{}");
					return;
				}
				out.push('{');
				for (index, (key, value)) in entries.iter().enumerate() {
					if index > 0 {
						out.push(',');
					}
					newline(out, indent, depth + 1);
					write_string(out, key);
					out.push(':');
					if indent.is_some() {
						out.push(' ');
					}
					value.write(out, indent, depth + 1);
				}
				newline(out, indent, depth);
				out.push('}');
			}
		}
	}
}

fn newline(out: &mut String, indent: Option<usize>, depth: usize) {
	if let Some(width) = indent {
		out.push('\n');
		for _ in 0..width * depth {
			out.push(' ');
		}
	}
}

fn write_string(out: &mut String, value: &str) {
	out.push('"');
	for c in value.chars() {
		match c {
			'"' => out.push_str("\\\""),
			'\\' => out.push_str("\\\\"),
			'\u{0008}' => out.push_str("\\b"),
			'\u{000C}' => out.push_str("\\f"),
			'\n' => out.push_str("\\n"),
			'\r' => out.push_str("\\r"),
			'\t' => out.push_str("\\t"),
			c if (c as u32) < 0x20 => {
				let _ = write!(out, "\\u{:04x}", c as u32);
			}
			c => out.push(c),
		}
	}
	out.push('"');
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn formats_numbers_like_javascript() {
		for (value, expected) in [
			(0.0, "0"),
			(-0.0, "0"),
			(1.0, "1"),
			(19.0, "19"),
			(1.2, "1.2"),
			(0.001, "0.001"),
			(12.345, "12.345"),
			(0.1 + 0.2, "0.30000000000000004"),
			(1e21, "1e+21"),
			(123456789012345680000.0, "123456789012345680000"),
			(1e-7, "1e-7"),
			(0.000001, "0.000001"),
			(1.5e-7, "1.5e-7"),
			(-2.5, "-2.5"),
			(3725.0, "3725"),
			(f64::NAN, "NaN"),
		] {
			assert_eq!(format_number(value), expected, "{value}");
		}
	}

	#[test]
	fn parses_numbers_like_javascript() {
		assert_eq!(number(" 2.5 "), 2.5);
		assert_eq!(number(""), 0.0);
		assert_eq!(number("0x10"), 16.0);
		assert_eq!(number("1e1"), 10.0);
		assert_eq!(number(".5"), 0.5);
		assert_eq!(number("5."), 5.0);
		assert_eq!(number("-Infinity"), f64::NEG_INFINITY);
		for nan in ["soon", "5s", "inf", "infinity", "NaN", "0x", "-0x10", "1e", "+-1", "."] {
			assert!(number(nan).is_nan(), "{nan}");
		}
	}

	#[test]
	fn whitespace_and_lengths() {
		assert_eq!(trim("\u{feff}\u{a0} x \u{3000}"), "x");
		assert_eq!(trim("\u{85}x"), "\u{85}x");
		assert_eq!(utf16_len("a🐴ž"), 4);
		assert_eq!(slice_utf16("ab🐴", 3), "ab\u{fffd}");
		assert_eq!(collapse_spaces("a \t\n b"), "a b");
	}

	#[test]
	fn stringifies_like_javascript() {
		let value = Json::Object(vec![
			("a".into(), Json::Array(vec![Json::Number(1.0), Json::Null])),
			("b".into(), Json::Object(vec![])),
			("c".into(), Json::str("\"\\\u{1}\u{2028}ž")),
		]);
		assert_eq!(value.compact(), "{\"a\":[1,null],\"b\":{},\"c\":\"\\\"\\\\\\u0001\u{2028}ž\"}");
		assert_eq!(
			value.pretty(),
			"{\n  \"a\": [\n    1,\n    null\n  ],\n  \"b\": {},\n  \"c\": \"\\\"\\\\\\u0001\u{2028}ž\"\n}"
		);
	}
}
