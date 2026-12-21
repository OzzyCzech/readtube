//! Rules about the repository that no compiler checks: versions in step, the dependency
//! allow-list, which code may touch the process and the network, and the release scripts.

use serde_json::Value;
use std::path::{Path, PathBuf};

fn root() -> &'static Path {
	Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &str) -> String {
	std::fs::read_to_string(root().join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn json(path: &str) -> Value {
	serde_json::from_str(&read(path)).unwrap()
}

#[test]
fn the_claude_code_plugin_has_the_crate_version() {
	let plugin = json(".claude-plugin/plugin.json");
	let marketplace = json(".claude-plugin/marketplace.json");
	assert_eq!(plugin["version"], env!("CARGO_PKG_VERSION"), "run scripts/version.sh to change the version");
	assert!(root().join(plugin["icon"].as_str().unwrap()).exists());
	let names: Vec<&Value> = marketplace["plugins"].as_array().unwrap().iter().map(|entry| &entry["name"]).collect();
	assert_eq!(names, [&plugin["name"]]);
}

#[test]
fn the_skill_runs_the_installed_cli() {
	let skill = read("skills/readtube/SKILL.md");
	assert!(skill.starts_with("---\nname: readtube\n"));
	assert!(skill.contains("\nallowed-tools: Bash(readtube:*)\n"));
	for file in ["skills/readtube/SKILL.md", "llms-install.md", "README.md"] {
		let text = read(file);
		assert!(!text.contains("npx"), "{file} still runs the CLI through npx");
		assert!(text.contains("brew install ozzyczech/tap/readtube"), "{file} does not say how to install the CLI");
	}
}

/// Every runtime dependency is a deliberate choice: the binary should stay small.
#[test]
fn dependencies_are_on_the_allow_list() {
	let manifest = read("Cargo.toml");
	let mut section = "";
	let mut dependencies = Vec::new();
	for line in manifest.lines() {
		if line.starts_with('[') {
			section = line;
		} else if section == "[dependencies]"
			&& let Some((name, _)) = line.split_once(" = ")
		{
			dependencies.push(name.trim().to_string());
		}
	}
	assert_eq!(dependencies, ["ctrlc", "serde_json", "sha2", "unicode-normalization", "ureq"]);
}

fn sources(directory: &Path, files: &mut Vec<PathBuf>) {
	for entry in std::fs::read_dir(directory).unwrap() {
		let path = entry.unwrap().path();
		if path.is_dir() {
			sources(&path, files);
		} else if path.extension().is_some_and(|extension| extension == "rs") {
			files.push(path);
		}
	}
}

/// Only the process wiring touches files, the environment, standard streams and signals, and only
/// the transport touches the network; everything else gets them through `CliIo` and `Transport`,
/// so tests can run it whole.
#[test]
fn only_the_process_and_the_transport_reach_outside() {
	let mut files = Vec::new();
	sources(&root().join("src"), &mut files);
	assert!(files.len() > 10);
	let rules: [(&str, &[&str]); 7] = [
		("std::fs", &["src/main.rs", "src/cli/cache.rs"]),
		("std::env", &["src/main.rs"]),
		("std::process", &["src/main.rs", "src/cli/cache.rs"]),
		("std::io::std", &["src/main.rs"]),
		("ctrlc", &["src/main.rs"]),
		("ureq", &["src/http.rs"]),
		("std::net", &[]),
	];
	for file in files {
		let relative = file.strip_prefix(root()).unwrap().to_string_lossy().replace('\\', "/");
		let text = std::fs::read_to_string(&file).unwrap();
		// Unit tests may use temporary files.
		let source = text.split("#[cfg(test)]\nmod tests").next().unwrap();
		for (pattern, allowed) in rules {
			assert!(
				allowed.contains(&relative.as_str()) || !source.contains(pattern),
				"{relative} uses {pattern}; only {allowed:?} may"
			);
		}
	}
}

#[cfg(unix)]
mod homebrew {
	use super::root;
	use std::process::Command;

	const SUMS: &str = "\
1111111111111111111111111111111111111111111111111111111111111111  readtube-darwin-arm64.tar.gz
2222222222222222222222222222222222222222222222222222222222222222  readtube-darwin-x64.tar.gz
3333333333333333333333333333333333333333333333333333333333333333 *readtube-linux-arm64.tar.gz
4444444444444444444444444444444444444444444444444444444444444444  readtube-linux-x64.tar.gz
5555555555555555555555555555555555555555555555555555555555555555  readtube-windows-x64.zip
";

	fn formula(version: &str, sums: &str) -> (bool, String, String) {
		static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
		let number = COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
		let file = std::env::temp_dir().join(format!("readtube-sums-{}-{number}", std::process::id()));
		std::fs::write(&file, sums).unwrap();
		let output = Command::new("sh")
			.arg(root().join("scripts/homebrew-formula.sh"))
			.arg(version)
			.arg(&file)
			.output()
			.unwrap();
		let _ = std::fs::remove_file(&file);
		(output.status.success(), String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap())
	}

	#[test]
	fn pins_each_os_and_cpu_to_its_release_archive_and_checksum() {
		let (ok, formula, stderr) = formula("1.2.3", SUMS);
		assert!(ok, "{stderr}");
		let release = "https://github.com/OzzyCzech/readtube/releases/download/v1.2.3";
		let block = |cpu: &str, asset: &str, digit: &str| {
			format!("    on_{cpu} do\n      url \"{release}/{asset}\"\n      sha256 \"{}\"\n    end", digit.repeat(64))
		};
		assert!(formula.contains(&format!(
			"  on_macos do\n{}\n{}\n  end",
			block("arm", "readtube-darwin-arm64.tar.gz", "1"),
			block("intel", "readtube-darwin-x64.tar.gz", "2")
		)));
		assert!(formula.contains(&format!(
			"  on_linux do\n{}\n{}\n  end",
			block("arm", "readtube-linux-arm64.tar.gz", "3"),
			block("intel", "readtube-linux-x64.tar.gz", "4")
		)));
		assert!(formula.starts_with("# Generated by scripts/homebrew-formula.sh"));
		assert!(formula.contains("\nclass Readtube < Formula\n"));
		assert!(formula.contains("  bin.install \"readtube\"\n"));
		assert!(formula.contains("shell_output(\"#{bin}/readtube --version\")"));
		assert!(!formula.contains("windows"));
		assert!(formula.ends_with("end\n"));
	}

	#[test]
	fn refuses_a_missing_checksum_or_an_invalid_version() {
		let incomplete: String =
			SUMS.lines().filter(|line| !line.contains("linux-x64")).map(|l| format!("{l}\n")).collect();
		let (ok, stdout, stderr) = formula("1.2.3", &incomplete);
		assert!(!ok);
		assert_eq!(stdout, "");
		assert!(stderr.contains("readtube-linux-x64.tar.gz"), "{stderr}");
		let (ok, _, stderr) = formula("v1.2.3", SUMS);
		assert!(!ok);
		assert!(stderr.contains("Invalid version"), "{stderr}");
	}
}
