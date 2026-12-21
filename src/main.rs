//! The `readtube` process: arguments, standard streams, Ctrl+C, files and the cache.
//! Everything else is in `cli::run`.

use readtube::cli::cache::{FileCache, cache_directory};
use readtube::cli::run::{Cache, CliIo, exit, run};
use readtube::http::{HttpTransport, Transport};
use std::io::{IsTerminal, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};

static ABORT: AtomicBool = AtomicBool::new(false);

struct Process {
	transport: HttpTransport,
	cache: Option<FileCache>,
}

impl CliIo for Process {
	fn stdout(&self, text: &str) -> Result<(), String> {
		let mut stdout = std::io::stdout().lock();
		match stdout.write_all(text.as_bytes()).and_then(|()| stdout.flush()) {
			Ok(()) => Ok(()),
			// Downstream commands like `head` may close the pipe early; that is not an error.
			Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => std::process::exit(exit::OK),
			Err(error) => Err(error.to_string()),
		}
	}

	fn stderr(&self, text: &str) {
		let _ = std::io::stderr().write_all(text.as_bytes());
	}

	fn read_stdin(&self) -> Result<String, String> {
		let stdin = std::io::stdin();
		if stdin.is_terminal() {
			return Ok(String::new());
		}
		let mut bytes = Vec::new();
		stdin.lock().read_to_end(&mut bytes).map_err(|error| error.to_string())?;
		Ok(String::from_utf8_lossy(&bytes).into_owned())
	}

	fn write_file(&self, path: &str, content: &str) -> Result<(), String> {
		std::fs::write(path, content).map_err(|error| format!("{error}: {path}"))
	}

	fn is_directory(&self, path: &str) -> Result<bool, String> {
		std::fs::metadata(path).map(|meta| meta.is_dir()).map_err(|error| error.to_string())
	}

	fn make_directory(&self, path: &str) -> Result<(), String> {
		std::fs::create_dir_all(path).map_err(|error| format!("{error}: {path}"))
	}

	fn transport(&self) -> &dyn Transport {
		&self.transport
	}

	fn abort(&self) -> Option<&AtomicBool> {
		Some(&ABORT)
	}

	fn cache(&self) -> Option<&dyn Cache> {
		self.cache.as_ref().map(|cache| cache as &dyn Cache)
	}
}

/// The on-disk cache, unless READTUBE_NO_CACHE is set. Without a home directory, the default
/// location would be relative to the working directory, so there is no cache then; a relative
/// READTUBE_CACHE_DIR is used as given.
fn open_cache() -> Option<FileCache> {
	let env = |name: &str| std::env::var_os(name).map(|value| value.to_string_lossy().into_owned());
	let is_set = |name: &str| env(name).is_some_and(|value| !value.is_empty());
	if is_set("READTUBE_NO_CACHE") {
		return None;
	}
	let home = std::env::home_dir().unwrap_or_default();
	let directory = cache_directory(&env, std::env::consts::OS, &home);
	if !directory.is_absolute() && !is_set("READTUBE_CACHE_DIR") {
		return None;
	}
	Some(FileCache::new(directory))
}

fn main() {
	std::panic::set_hook(Box::new(|info| {
		let message = info
			.payload()
			.downcast_ref::<&str>()
			.map(|s| s.to_string())
			.or_else(|| info.payload().downcast_ref::<String>().cloned())
			.unwrap_or_else(|| info.to_string());
		let _ = writeln!(std::io::stderr(), "readtube: unexpected error: {message}");
		std::process::exit(exit::ERROR);
	}));
	// The first Ctrl+C stops the requests (exit code 130), the second one the process.
	let _ = ctrlc::set_handler(|| {
		if ABORT.swap(true, Ordering::SeqCst) {
			std::process::exit(exit::ABORTED);
		}
	});

	let argv: Vec<String> = std::env::args_os().skip(1).map(|arg| arg.to_string_lossy().into_owned()).collect();
	let env = |name: &str| std::env::var_os(name).map(|value| value.to_string_lossy().into_owned());
	let process = Process { transport: HttpTransport::new(&env), cache: open_cache() };
	std::process::exit(run(&argv, &process));
}
