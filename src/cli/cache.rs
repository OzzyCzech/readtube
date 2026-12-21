//! The on-disk result cache: one file per entry, named by the SHA-256 of its key.

use super::run::Cache;
use sha2::{Digest, Sha256};
use std::cell::Cell;
use std::fmt::Write as _;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// How long a cached result is used: 3 days.
pub const CACHE_TTL: Duration = Duration::from_secs(3 * 24 * 60 * 60);

/// The cache directory: `READTUBE_CACHE_DIR`, else `$XDG_CACHE_HOME/readtube`, else the
/// platform's cache location (`~/Library/Caches/readtube` on macOS, `%LOCALAPPDATA%\readtube\Cache`
/// on Windows, `~/.cache/readtube` elsewhere).
pub fn cache_directory(env: &dyn Fn(&str) -> Option<String>, platform: &str, home: &Path) -> PathBuf {
	let var = |name: &str| env(name).filter(|value| !value.is_empty());
	if let Some(directory) = var("READTUBE_CACHE_DIR") {
		return PathBuf::from(directory);
	}
	if let Some(xdg) = var("XDG_CACHE_HOME") {
		return Path::new(&xdg).join("readtube");
	}
	match platform {
		"macos" => home.join("Library").join("Caches").join("readtube"),
		"windows" => {
			let local = var("LOCALAPPDATA").map_or_else(|| home.join("AppData").join("Local"), PathBuf::from);
			local.join("readtube").join("Cache")
		}
		_ => home.join(".cache").join("readtube"),
	}
}

/// A cache of one file per entry. An entry older than the TTL is a miss; expired entries are
/// removed on the first write. Writes go to a temporary file first, so a reader never sees half
/// an entry.
pub struct FileCache {
	directory: PathBuf,
	ttl: Duration,
	now: fn() -> SystemTime,
	pruned: Cell<bool>,
}

impl FileCache {
	pub fn new(directory: PathBuf) -> Self {
		Self::with_clock(directory, CACHE_TTL, SystemTime::now)
	}

	pub fn with_clock(directory: PathBuf, ttl: Duration, now: fn() -> SystemTime) -> Self {
		FileCache { directory, ttl, now, pruned: Cell::new(false) }
	}

	fn path(&self, key: &str) -> PathBuf {
		self.directory.join(format!("{}.json", hex(&Sha256::digest(key.as_bytes()))))
	}

	fn is_expired(&self, modified: SystemTime) -> bool {
		(self.now)().duration_since(modified).is_ok_and(|age| age > self.ttl)
	}

	fn prune(&self) -> Result<(), String> {
		for entry in fs::read_dir(&self.directory).map_err(|error| error.to_string())?.flatten() {
			let name = entry.file_name();
			if !is_entry_name(&name.to_string_lossy()) {
				continue;
			}
			if let Ok(modified) = entry.metadata().and_then(|meta| meta.modified())
				&& self.is_expired(modified)
			{
				let _ = fs::remove_file(entry.path());
			}
		}
		Ok(())
	}
}

impl Cache for FileCache {
	fn get(&self, key: &str) -> Result<Option<String>, String> {
		let file = self.path(key);
		let modified = match fs::metadata(&file).and_then(|meta| meta.modified()) {
			Ok(modified) => modified,
			Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
			Err(error) => return Err(error.to_string()),
		};
		if self.is_expired(modified) {
			return Ok(None);
		}
		match fs::read_to_string(&file) {
			Ok(text) => Ok(Some(text)),
			Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
			Err(error) => Err(error.to_string()),
		}
	}

	fn set(&self, key: &str, value: &str) -> Result<(), String> {
		fs::create_dir_all(&self.directory).map_err(|error| error.to_string())?;
		let file = self.path(key);
		let temporary = PathBuf::from(format!("{}.{}.tmp", file.display(), unique_suffix()));
		let result = fs::write(&temporary, value).and_then(|()| fs::rename(&temporary, &file));
		let _ = fs::remove_file(&temporary);
		result.map_err(|error| error.to_string())?;
		if !self.pruned.replace(true) {
			self.prune()?;
		}
		Ok(())
	}
}

/// Entries and their temporary files; pruning never touches other files.
/// `/^[0-9a-f]{64}\.json(?:\.[0-9a-f-]+\.tmp)?$/`
fn is_entry_name(name: &str) -> bool {
	let is_hex = |s: &str| s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
	if name.len() < 69 || !is_hex(&name[..64]) {
		return false;
	}
	let rest = &name[64..];
	if rest == ".json" {
		return true;
	}
	rest.strip_prefix(".json.").and_then(|r| r.strip_suffix(".tmp")).is_some_and(|middle| {
		!middle.is_empty() && middle.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b) || b == b'-')
	})
}

fn hex(bytes: &[u8]) -> String {
	let mut out = String::with_capacity(bytes.len() * 2);
	for byte in bytes {
		let _ = write!(out, "{byte:02x}");
	}
	out
}

/// A random-enough hex suffix for temporary files (process ID, time and a counter).
fn unique_suffix() -> String {
	use std::sync::atomic::{AtomicU64, Ordering};
	static COUNTER: AtomicU64 = AtomicU64::new(0);
	let nanos = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
	format!("{:x}-{nanos:x}-{:x}", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn temp_dir(name: &str) -> PathBuf {
		let dir = std::env::temp_dir().join(format!("readtube-test-{name}-{}", unique_suffix()));
		let _ = fs::remove_dir_all(&dir);
		dir
	}

	#[test]
	fn directory_per_platform() {
		let home = Path::new("/home/u");
		let none = |_: &str| None;
		assert_eq!(cache_directory(&none, "linux", home), PathBuf::from("/home/u/.cache/readtube"));
		assert_eq!(cache_directory(&none, "macos", home), PathBuf::from("/home/u/Library/Caches/readtube"));
		let xdg = |name: &str| (name == "XDG_CACHE_HOME").then(|| "/xdg".to_string());
		assert_eq!(cache_directory(&xdg, "macos", home), PathBuf::from("/xdg/readtube"));
		let own = |name: &str| match name {
			"READTUBE_CACHE_DIR" => Some("/own".to_string()),
			"XDG_CACHE_HOME" => Some("/xdg".to_string()),
			_ => None,
		};
		assert_eq!(cache_directory(&own, "linux", home), PathBuf::from("/own"));
		let empty = |_: &str| Some(String::new());
		assert_eq!(cache_directory(&empty, "linux", home), PathBuf::from("/home/u/.cache/readtube"));
	}

	#[test]
	fn stores_and_returns_values_creating_the_directory() {
		let dir = temp_dir("store").join("nested");
		let cache = FileCache::new(dir.clone());
		assert_eq!(cache.get("k").unwrap(), None);
		cache.set("k", "value").unwrap();
		assert_eq!(cache.get("k").unwrap().as_deref(), Some("value"));
		let names: Vec<String> =
			fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
		assert_eq!(names.len(), 1);
		assert!(is_entry_name(&names[0]), "{}", names[0]);
		let _ = fs::remove_dir_all(dir.parent().unwrap());
	}

	#[test]
	fn expired_entries_are_misses_and_the_first_write_removes_them() {
		let dir = temp_dir("expire");
		let fresh = FileCache::new(dir.clone());
		fresh.set("old", "1").unwrap();
		fs::write(dir.join("notes.txt"), "keep").unwrap();
		fn later() -> SystemTime {
			SystemTime::now() + Duration::from_secs(4 * 24 * 60 * 60)
		}
		let future = FileCache::with_clock(dir.clone(), CACHE_TTL, later);
		assert_eq!(future.get("old").unwrap(), None);
		future.set("new", "2").unwrap();
		assert!(!fresh.path("old").exists());
		assert!(dir.join("notes.txt").exists());
		let _ = fs::remove_dir_all(dir);
	}

	#[test]
	fn entry_names() {
		let hash = "a".repeat(64);
		assert!(is_entry_name(&format!("{hash}.json")));
		assert!(is_entry_name(&format!("{hash}.json.1a2b-3c.tmp")));
		assert!(!is_entry_name(&format!("{hash}.json.tmp")));
		assert!(!is_entry_name("notes.txt"));
		assert!(!is_entry_name(&format!("{}.json", "A".repeat(64))));
	}
}
