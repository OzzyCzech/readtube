//! Command-line parsing with the rules (and messages) of Node.js's `util.parseArgs` in strict
//! mode, which ReadTube 0.6 used: `--name value`, `--name=value`, `-n value`, `-nvalue`, short
//! flag groups (`-tg`), `--` ends the options, and an option value that looks like an option
//! is rejected as ambiguous.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
	Boolean,
	String,
}

pub struct OptionSpec {
	pub name: &'static str,
	pub short: Option<char>,
	pub kind: Kind,
}

/// The parsed options: each occurrence in order (repeated options keep every value).
#[derive(Debug, Default)]
pub struct Parsed {
	pub values: Vec<(&'static str, Option<String>)>,
	pub positionals: Vec<String>,
}

impl Parsed {
	pub fn flag(&self, name: &str) -> bool {
		self.values.iter().any(|(key, _)| *key == name)
	}

	/// The last value of a string option.
	pub fn value(&self, name: &str) -> Option<&str> {
		self.values.iter().rev().find(|(key, _)| *key == name).and_then(|(_, value)| value.as_deref())
	}

	/// Every value of a string option.
	pub fn all(&self, name: &str) -> Vec<&str> {
		self.values.iter().filter(|(key, _)| *key == name).filter_map(|(_, value)| value.as_deref()).collect()
	}
}

struct Token {
	name: String,
	raw_name: String,
	value: Option<String>,
	inline_value: bool,
}

enum Item {
	Option(Token),
	Positional(String),
}

pub fn parse(args: &[String], options: &[OptionSpec]) -> Result<Parsed, String> {
	let spec = |name: &str| options.iter().find(|option| option.name == name);
	let long_for_short = |short: char| -> String {
		options
			.iter()
			.find(|option| option.short == Some(short))
			.map_or(short.to_string(), |option| option.name.to_string())
	};
	let is_string = |name: &str| spec(name).is_some_and(|option| option.kind == Kind::String);

	let mut items = Vec::new();
	let mut remaining: Vec<String> = args.to_vec();
	remaining.reverse();
	while let Some(arg) = remaining.pop() {
		let next = remaining.last().cloned();
		let chars: Vec<char> = arg.chars().collect();
		if arg == "--" {
			while let Some(rest) = remaining.pop() {
				items.push(Item::Positional(rest));
			}
			break;
		}
		let is_short_like = chars.len() >= 2 && chars[0] == '-' && chars[1] != '-';
		if is_short_like && chars.len() == 2 {
			// -f or -f value
			let name = long_for_short(chars[1]);
			let mut value = None;
			if is_string(&name) && next.is_some() {
				value = remaining.pop();
			}
			items.push(Item::Option(Token { name, raw_name: arg.clone(), value, inline_value: false }));
			continue;
		}
		if is_short_like && !is_string(&long_for_short(chars[1])) {
			// A group: -abc becomes -a -b -c; a string option in the middle takes the rest.
			let mut expanded = Vec::new();
			for index in 1..chars.len() {
				let short = chars[index];
				if !is_string(&long_for_short(short)) || index == chars.len() - 1 {
					expanded.push(format!("-{short}"));
				} else {
					expanded.push(format!("-{}", chars[index..].iter().collect::<String>()));
					break;
				}
			}
			for item in expanded.into_iter().rev() {
				remaining.push(item);
			}
			continue;
		}
		if is_short_like {
			// -fVALUE
			let short = chars[1];
			items.push(Item::Option(Token {
				name: long_for_short(short),
				raw_name: format!("-{short}"),
				value: Some(chars[2..].iter().collect()),
				inline_value: true,
			}));
			continue;
		}
		if chars.len() > 2 && arg.starts_with("--") {
			// `--name=value` when there is a "=" after the first character of the name; the
			// name then ends at the first "=".
			let has_value = chars[3..].contains(&'=');
			match arg.find('=').filter(|_| has_value) {
				None => {
					let name = arg[2..].to_string();
					let mut value = None;
					if is_string(&name) && next.is_some() {
						value = remaining.pop();
					}
					items.push(Item::Option(Token { name, raw_name: arg.clone(), value, inline_value: false }));
				}
				Some(equals) => {
					let name = arg[2..equals].to_string();
					items.push(Item::Option(Token {
						raw_name: format!("--{name}"),
						name,
						value: Some(arg[equals + 1..].to_string()),
						inline_value: true,
					}));
				}
			}
			continue;
		}
		items.push(Item::Positional(arg));
	}

	let mut parsed = Parsed::default();
	for item in items {
		match item {
			Item::Positional(value) => parsed.positionals.push(value),
			Item::Option(token) => {
				let Some(option) = spec(&token.name) else {
					return Err(format!(
						"Unknown option '{raw}'. To specify a positional argument starting with a '-', place it at the \
						 end of the command after '--', as in '-- {quoted}",
						raw = token.raw_name,
						quoted = crate::js::Json::str(&token.raw_name).compact()
					));
				};
				let short_and_long = match option.short {
					Some(short) => format!("-{short}, --{}", option.name),
					None => format!("--{}", option.name),
				};
				match option.kind {
					Kind::String if token.value.is_none() => {
						return Err(format!("Option '{short_and_long} <value>' argument missing"));
					}
					Kind::Boolean if token.value.is_some() => {
						return Err(format!("Option '{short_and_long}' does not take an argument"));
					}
					_ => {}
				}
				if !token.inline_value
					&& let Some(value) = &token.value
					&& value.chars().count() > 1
					&& value.starts_with('-')
				{
					let example = if token.raw_name.starts_with("--") {
						format!("'{}=-XYZ'", token.raw_name)
					} else {
						format!("'--{}=-XYZ' or '{}-XYZ'", token.name, token.raw_name)
					};
					return Err(format!(
						"Option '{raw}' argument is ambiguous.\nDid you forget to specify the option argument for \
						 '{raw}'?\nTo specify an option argument starting with a dash use {example}.",
						raw = token.raw_name
					));
				}
				parsed.values.push((option.name, token.value));
			}
		}
	}
	Ok(parsed)
}
