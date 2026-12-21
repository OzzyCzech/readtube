use crate::js;
use crate::types::Chapter;

/// YouTube only shows description chapters when there are at least this many…
const MIN_CHAPTERS: usize = 3;
/// …and every chapter lasts at least this many seconds.
const MIN_CHAPTER_SECONDS: f64 = 10.0;

/// Chapters from a video description, by the rules YouTube uses to show them: a list of lines
/// starting with timestamps, the first at 0:00, at least three, in ascending order, each at least
/// 10 seconds long (the last one too, when the video's duration is known). Anything else, such as
/// timestamps inside prose, yields no chapters rather than a guess.
pub fn parse_chapters(description: &str, duration: Option<f64>) -> Option<Vec<Chapter>> {
	let lines: Vec<&str> = split_lines(description);
	let first = lines.iter().position(|line| parse_line(line).is_some_and(|chapter| chapter.start == 0.0))?;

	let mut chapters = Vec::new();
	for line in &lines[first..] {
		if js::trim(line).is_empty() {
			continue;
		}
		match parse_line(line) {
			Some(chapter) => chapters.push(chapter),
			None => break,
		}
	}
	is_valid(&chapters, duration).then_some(chapters)
}

/// `split(/\r?\n/)`
pub fn split_lines(text: &str) -> Vec<&str> {
	text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line)).collect()
}

/// Matches a chapter line, as this regular expression does:
///
/// ```text
/// ^[\s•·*▶►-]*[([]?(?:(\d{1,2}):)?(\d{1,3}):(\d{2})[)\]]?(?=[\s\-–—|:.]|$)[\s\-–—|:.]*(.*)$
/// ```
///
/// The alternatives are tried in the order the regular expression's backtracking tries them,
/// so the first match is the same.
fn parse_line(line: &str) -> Option<Chapter> {
	let chars: Vec<char> = line.chars().collect();
	let mut i = 0;
	while i < chars.len() && (js::is_space(chars[i]) || "•·*▶►-".contains(chars[i])) {
		i += 1;
	}
	let mut starts = vec![i];
	if i < chars.len() && (chars[i] == '(' || chars[i] == '[') {
		starts.insert(0, i + 1);
	}
	let digits_at = |from: usize, len: usize| -> bool {
		from + len <= chars.len() && chars[from..from + len].iter().all(char::is_ascii_digit)
	};
	let number = |from: usize, len: usize| -> String { chars[from..from + len].iter().collect() };

	for start in starts {
		// (?:(\d{1,2}):)? — the group is tried first, its digits greedily.
		let mut hour_options: Vec<Option<usize>> = Vec::new();
		for len in [2, 1] {
			if digits_at(start, len) && chars.get(start + len) == Some(&':') {
				hour_options.push(Some(len));
			}
		}
		hour_options.push(None);
		for hours in hour_options {
			let minutes_from = hours.map_or(start, |len| start + len + 1);
			for minutes_len in [3, 2, 1] {
				if !digits_at(minutes_from, minutes_len) || chars.get(minutes_from + minutes_len) != Some(&':') {
					continue;
				}
				let seconds_from = minutes_from + minutes_len + 1;
				if !digits_at(seconds_from, 2) {
					continue;
				}
				let after_time = seconds_from + 2;
				let mut ends = Vec::new();
				if matches!(chars.get(after_time), Some(')') | Some(']')) {
					ends.push(after_time + 1);
				}
				ends.push(after_time);
				for end in ends {
					let lookahead = match chars.get(end) {
						None => true,
						Some(&c) => is_separator(c),
					};
					if !lookahead {
						continue;
					}
					let mut title_from = end;
					while title_from < chars.len() && is_separator(chars[title_from]) {
						title_from += 1;
					}
					// (.*)$ — the rest of the line, which must not contain a line terminator.
					if chars[title_from..].iter().any(|&c| js::is_line_terminator(c)) {
						continue;
					}
					let rest: String = chars[title_from..].iter().collect();
					return chapter(
						hours.map(|len| number(start, len)),
						&number(minutes_from, minutes_len),
						&number(seconds_from, 2),
						&rest,
					);
				}
			}
		}
	}
	None
}

/// `[\s\-–—|:.]`
fn is_separator(c: char) -> bool {
	js::is_space(c) || "-–—|:.".contains(c)
}

fn chapter(hours: Option<String>, minutes: &str, seconds: &str, rest: &str) -> Option<Chapter> {
	let title = js::trim(rest);
	let seconds: f64 = seconds.parse().ok()?;
	let minutes_value: f64 = minutes.parse().ok()?;
	if title.is_empty() || seconds > 59.0 {
		return None;
	}
	if hours.is_some() && (minutes.len() != 2 || minutes_value > 59.0) {
		return None;
	}
	let hours: f64 = hours.map_or(Some(0.0), |h| h.parse().ok())?;
	Some(Chapter { title: title.to_string(), start: hours * 3600.0 + minutes_value * 60.0 + seconds })
}

fn is_valid(chapters: &[Chapter], duration: Option<f64>) -> bool {
	if chapters.len() < MIN_CHAPTERS {
		return false;
	}
	if chapters.windows(2).any(|pair| pair[1].start - pair[0].start < MIN_CHAPTER_SECONDS) {
		return false;
	}
	let last = &chapters[chapters.len() - 1];
	duration.is_none_or(|duration| duration - last.start >= MIN_CHAPTER_SECONDS)
}
