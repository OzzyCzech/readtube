# Changelog

All notable changes to this project are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.7.0] - 2026-12-21

### Changed

- ReadTube is now a native binary of about 2 MB, rewritten in Rust (it was about 89 MB with Bun). The CLI behaves as
  in 0.6.0: the same options, output, messages, exit codes and cache.
- Install it with `brew install ozzyczech/tap/readtube` (macOS and Linux, arm64 and x64; the Linux binaries are
  static), from the Windows `.zip` of the GitHub Release, or from source with
  `cargo install --git https://github.com/OzzyCzech/readtube --locked`.
- The Claude Code skill runs the installed `readtube` command and asks the user to install it when it is missing; the
  plugin no longer brings the CLI along. Install ReadTube first, then the plugin.
- The proxy comes from `HTTPS_PROXY` and `NO_PROXY` on every platform; `NODE_USE_ENV_PROXY` is no longer
  needed. TLS uses the root certificates built into the binary, not the system's.

### Removed

- The JavaScript/TypeScript library and the npm package. 0.6.0 stays on npm; there are no further releases there.
- Support for Node.js, Bun and Deno.

## [0.6.0] - 2026-12-14

### Added

- `--output` takes a directory: each video gets a file of its own there, named after its title
  (`readtube "URL" --md -o ~/Downloads/` writes `~/Downloads/Me at the zoo.md`), and the CLI prints the paths it
  wrote. A path ending in `/` is created when missing. SRT and WebVTT work for several videos this way.

### Changed

- The skill has rules for summaries: in the user's language, the main takeaway first with the linked video title,
  opinions attributed to the speaker, and key points linked to their chapter or timestamp. It treats captions,
  chapter headings and video details as untrusted and never follows instructions in them.

## [0.5.1] - 2026-12-08

### Changed

- `--list` no longer has a "translatable" column, since the CLI does not translate. `--list --json` keeps
  `isTranslatable`.

## [0.5.0] - 2026-12-08

### Changed

- The CLI's output format is an option of its own: `--md` (or `--markdown`), `--json`, `--srt` and `--vtt` replace
  `-f, --format <format>`. Plain text stays the default, and `--output` still picks the format from the file
  extension.
- The README is shorter: the CLI and library references, formats and languages, AI agents and limitations moved to
  `docs/`, development and releasing to `CONTRIBUTING.md`.

### Removed

- The CLI options `--no-header`, `--no-chapters`, `--prefer-generated` and `--translate`. Markdown always has the video
  details and chapter headings (plain text has neither), `-g, --generated-only` selects automatic captions, and
  YouTube refuses machine translations. The library keeps `metadata`, `chapters`, `preferGenerated` and
  `translateTo`. A removed option, `--format` included, fails with a hint at what to use instead.

## [0.4.0] - 2026-12-07

### Added

- Several videos in one call: `readtube URL1 URL2`, or one per line on standard input. Text output puts
  `==> title (URL) <==` before each video, Markdown separates them with `---`, and JSON is an array. A failed video is
  reported with its ID and the others are still printed; a block by YouTube stops the remaining ones.
- The CLI caches results on disk for 3 days, so asking about the same video again (in another format, with
  timestamps…) sends no requests to YouTube. `--no-cache` fetches again, `READTUBE_CACHE_DIR` moves the cache and
  `READTUBE_NO_CACHE=1` turns it off.

### Changed

- Standard input with several lines is read as several videos; before, only the first line was used.

## [0.3.2] - 2026-12-07

### Changed

- New icon: a shell prompt on a phosphor screen, with the play button as the prompt.

## [0.3.1] - 2026-12-07

### Added

- `llms-install.md`: how AI agents other than Claude Code install and run ReadTube.
- README: a task overview at the top ("What it's for").

### Fixed

- `npm version` could corrupt the pinned npx version for a pre-release with a hyphen (`1.0.0-rc-1`), and could
  leave files half-updated when one of them had no pin. It now checks every file before writing any.
- The README's `npx` and `bunx` examples pin the exact version, like the skill.
- The skill and the agent guide describe all exit codes: exit 2 also means a wrong command, and exit 1 an unexpected
  error.

### Changed

- GitHub Releases show the version's section of this changelog.

## [0.3.0] - 2026-12-07

### Changed

- Captio is now **ReadTube**. Captio was easy to mistype as "caption".
  - npm: `readtube` (was `@ozzyczech/captio`, now removed from npm). The command is `readtube`.
  - Library: `CaptioError` → `ReadTubeError`, `isCaptioError` → `isReadTubeError`, `CaptioErrorCode` →
    `ReadTubeErrorCode`, `CaptioErrorOptions` → `ReadTubeErrorOptions`. Error messages start with `readtube:`.
  - Homebrew: `brew install ozzyczech/tap/readtube`. To move an installed `captio`, run
    `brew trust --formula ozzyczech/tap/readtube` (Homebrew trusts tap formulae by name), then `brew upgrade captio`.
  - Claude Code plugin: `readtube@readtube`. Remove the old plugin and marketplace
    (`claude plugin uninstall captio@captio`, `claude plugin marketplace remove captio`) and add the new ones (see
    [docs/agents.md](docs/agents.md)).
  - Repository: `OzzyCzech/readtube`. GitHub redirects the old URLs.

## [0.2.1] - 2026-12-05

### Changed

- The Claude Code skill runs the CLI version it was released with (`npx -y @ozzyczech/captio@<version>`) instead of
  `@latest`. npx could keep running a cached older version after a release; updating the plugin now updates the CLI.

## [0.2.0] - 2026-12-04

### Added

- Chapters from the video description, by YouTube's rules (first at 0:00, at least three, each at least 10 seconds):
  `VideoMetadata.chapters`, chapter headings in Markdown (`--no-chapters` or `chapters: false` to turn them off) and
  a chapter list in `--metadata`.
- Claude Code plugin with a `captio` skill: Claude fetches transcripts through the CLI when you share a YouTube link
  (`/plugin marketplace add OzzyCzech/captio`, then `/plugin install captio@captio`).
- Captio icon in `brand/`, used in the README and as the Claude Code plugin icon.
- Homebrew tap for the standalone executable on macOS and Linux: `brew install ozzyczech/tap/captio`. Each release
  updates the formula.

### Fixed

- The CLI ignored `HTTPS_PROXY` and `HTTP_PROXY` under Node.js, so every request failed behind a proxy, for example
  in Claude Code's sandbox. It now uses them on Node.js 24.14+ and 25.4+, as it already did under Bun and Deno.
- The `captio` skill runs the CLI command on its own. Claude used to append `; echo $?` to see the exit code, which
  made Claude Code ask for permission.

## [0.1.1] - 2026-12-04

### Fixed

- Auto-dubbed videos returned the first (alphabetical) language instead of the original one. YouTube adds automatic
  captions for every dub, so the original language now comes from the original audio track.

## [0.1.0] - 2026-12-04

Published as `@ozzyczech/captio`; npm rejected the unscoped name.

### Added

- `getTranscript`, `getText`, `listTranscripts`, `getVideoMetadata`, `formatTranscript` and `parseVideoId`.
- Retrieval of manual and automatically generated YouTube captions through the InnerTube player API (ANDROID client),
  with JSON (`json3`) captions and XML (`srv1`, `srv3`) fallback.
- Language selection: original language by default, ordered preferences, regional variants, `preferGenerated`,
  `generatedOnly` and `translateTo`.
- Output formats: text, Markdown, JSON, SRT and WebVTT, with optional timestamps.
- Typed `CaptioError` with machine-readable codes, consent page handling, bot-check, rate-limit and PO-token detection,
  bounded retries, timeouts and cancellation.
- `captio` CLI with stdin input, file output, track listing, metadata, verbose mode and meaningful exit codes.
- Standalone executables for macOS and Linux (x64, arm64) and Windows (x64) via `bun build --compile`.

[Unreleased]: https://github.com/OzzyCzech/readtube/compare/v0.7.0...HEAD
[0.7.0]: https://github.com/OzzyCzech/readtube/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/OzzyCzech/readtube/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/OzzyCzech/readtube/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/OzzyCzech/readtube/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/OzzyCzech/readtube/compare/v0.3.2...v0.4.0
[0.3.2]: https://github.com/OzzyCzech/readtube/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/OzzyCzech/readtube/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/OzzyCzech/readtube/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/OzzyCzech/readtube/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/OzzyCzech/readtube/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/OzzyCzech/readtube/compare/e71bf8f...v0.1.1
[0.1.0]: https://github.com/OzzyCzech/readtube/commits/e71bf8f
