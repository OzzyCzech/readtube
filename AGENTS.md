# AGENTS.md

Guidance for AI coding agents and contributors working on ReadTube.

## What ReadTube is

A command-line tool, written in Rust, that retrieves **existing** YouTube captions through YouTube's unofficial
InnerTube API and formats them as text, Markdown, JSON, SRT or WebVTT. No audio/video downloads, no speech
recognition, no AI rewriting of transcripts. It ships as a single small binary; the crate's library exists for the
tests and has no stable API.

Out of scope until a real use case needs it: web app, REST API, MCP server, database, auth, a public library API,
a provider or plugin architecture, other video platforms, whole channels or playlists.

## Commands

```bash
cargo build                    # debug build → target/debug/readtube
cargo run -- "URL"             # run the CLI from source
cargo test                     # unit, golden, CLI, process and repository tests (no network) – must pass before every commit
cargo fmt                      # rustfmt (CI runs cargo fmt --check)
cargo clippy --all-targets -- -D warnings
READTUBE_LIVE=1 cargo test --test live   # live YouTube tests – manual only, never in CI
cargo build --release          # optimized, stripped binary → target/release/readtube
scripts/version.sh <patch|minor|major|x.y.z>   # release: version, commit, tag; then git push --follow-tags

# skill evals – manual only, live YouTube, costs API usage; they run the first `readtube` on PATH (the build here)
PATH="$PWD/target/release:$PATH" claude plugin eval . --no-publish --allow-tools 'Bash(readtube:*)' 'WebFetch(domain:www.youtube.com)'
```

## Architecture

```text
src/
├── main.rs               the process: arguments, stdio, Ctrl+C, files, cache directory, panic hook – the only code that touches the OS
├── lib.rs                module list; the library exists for tests and has no stable API
├── cli/
│   ├── run.rs            run(argv, io) – help, options, output, exit codes, file names; testable through the CliIo trait
│   ├── args.rs           strict option parsing with Node.js util.parseArgs messages (kept from 0.6)
│   └── cache.rs          on-disk result cache (one file per entry, 3-day TTL) and its directory per platform
├── transcript.rs         get_transcript, list_transcripts, get_video_metadata, select_track
├── types.rs              Segment, Chapter, VideoMetadata, Track, Transcript and their JSON (all times in seconds)
├── error.rs              Error + ErrorCode
├── formatters.rs         text, markdown, json, srt, vtt, paragraphs, clocks
├── http.rs               Transport trait and the ureq transport (deadline, Ctrl+C, proxies from env, gzip)
├── js.rs                 JavaScript semantics the output depends on (whitespace, UTF-16 lengths, Number(), number formatting, JSON.stringify)
└── youtube/
    ├── config.rs         every YouTube-specific constant (client version, URLs, markers, timeouts)
    ├── video_id.rs       parse_video_id – URL/ID validation
    ├── url.rs            the WHATWG URL subset used for validation and caption URLs
    ├── client.rs         Session: watch page → API key → player request, retries, cookies, playability errors, metadata
    ├── captions.rs       track extraction, original language, caption URL validation, json3/XML parsing, normalization
    └── chapters.rs       chapters from the video description, by YouTube's rules
tests/
├── golden.rs + golden/   244 CLI scenarios and function cases recorded from 0.6.0 (the parity contract)
├── cli.rs                cache, interrupts, timeouts, failing output, request headers
├── process.rs            the built executable
├── package.rs            repository rules: plugin version = Cargo version, skill frontmatter, dependency allow-list, which modules may touch the OS/network, Homebrew formula script
├── live.rs               live YouTube, only with READTUBE_LIVE=1
├── common/mod.rs         simulated YouTube (route specs) + recording CliIo
└── fixtures/             sanitized YouTube responses
scripts/
├── version.sh            release: sets the version in Cargo.toml, Cargo.lock and plugin.json, commits and tags
└── homebrew-formula.sh   the Homebrew formula for a release, from its SHA256SUMS

.claude-plugin/           Claude Code plugin and marketplace manifests (plugin version = Cargo.toml version)
skills/readtube/SKILL.md  agent skill: runs the installed `readtube` command
llms-install.md           install and usage guide for other AI agents (points to the skill for the rules)
evals/                    `claude plugin eval` cases for the skill (prompt.md + graders/*.md per case)
brand/                    icon.svg (master) → icon.png (plugin icon); og, social-square, demo, logo-* images
docs/                     user docs: cli (options, error codes), transcripts (formats, JSON, languages), agents, limitations
```

Retrieval flow for one operation (one `Session`, at most 3 requests):

1. `parse_video_id` validates input; URLs are only ever built from the ID.
2. `GET https://www.youtube.com/watch?v=ID` → extract `INNERTUBE_API_KEY`; accept the consent wall once via a
   `CONSENT` cookie; CAPTCHA page → `IP_BLOCKED`.
3. `POST /youtubei/v1/player` with the ANDROID client context → playability check, captions, `videoDetails`.
4. Select a track (`select_track`), validate its `baseUrl` (must be `https://www.youtube.com/api/timedtext`),
   request `fmt=json3`, parse JSON or fall back to XML.

## Constraints

- **Only the process touches the OS.** `src/main.rs` alone uses the environment, standard streams and signals
  (`ctrlc`); files are `src/main.rs` and `src/cli/cache.rs` only. `src/http.rs` alone uses the network (`ureq`).
  Everything else gets them through `CliIo` and `Transport`, so tests run the whole CLI without them.
  `tests/package.rs` enforces this.
- **Dependencies are an allow-list:** `ctrlc`, `serde_json`, `sha2`, `unicode-normalization`, `ureq`, enforced by
  `tests/package.rs`. Adding one is a deliberate decision; the binary should stay small.
- **Parity.** `tests/golden` is the contract from 0.6.0: the same input must produce the same bytes (exit code,
  stdout, stderr, files, requests). An output change needs a deliberate change of the golden values. The JavaScript
  semantics the output depends on live in `src/js.rs`; use them, not Rust's own rules, wherever output is built.
- **SSRF safety.** Never fetch a user-supplied URL. Never fetch a URL from a YouTube response without validating its
  origin and path.
- **No circumvention.** No CAPTCHA solving, PO-token generation, IP rotation or sign-in. Detect and report instead.
- **Bounded retries.** Only network errors and HTTP 5xx are retried (`DEFAULT_RETRIES`, 2, exponential backoff).
  Never retry HTTP 429 or permanent errors.
- **Don't fabricate.** Omit metadata YouTube does not provide. Never return a language that was not requested, never
  translate silently.
- **Errors** about a video or YouTube are always an `Error` with an `ErrorCode`; keep `cause`, `video_id`, `status`
  where known. New failure modes get a mapping in `exit_code()` in `src/cli/run.rs` and a row in the error code table
  of `docs/cli.md`.
- **Cache.** Only the CLI caches: `run.rs` gets a `Cache` through `CliIo` (absent means off, as in tests), and
  `cache.rs` stores it on disk. The key holds the version, the video ID and every option that selects the track;
  formatting options are not part of it. Failures are never cached, and any cache error counts as a miss.
  Tests never touch the real cache directory.
- **Several videos** are fetched one after another, never in parallel, and a block (exit 4) stops the rest.
  One video must produce exactly the output it did before.
- **The skill and the docs follow the CLI.** When flags, formats or exit codes change, update
  `skills/readtube/SKILL.md`, `llms-install.md` and `docs/cli.md`. The skill runs the installed `readtube` command
  (`allowed-tools: Bash(readtube:*)`) and tells the user to install it when it is missing; `tests/package.rs` checks
  that. The plugin version follows `Cargo.toml` through `scripts/version.sh`; Claude Code caches installed plugins by
  the `plugin.json` version, so skill changes reach users with the next release.
- **Skill evals.** `evals/` holds `claude plugin eval` cases: when the skill triggers (and when it must not) and how
  it behaves (timestamps for quotes, no `--translate`, missing captions). Run them after changing `SKILL.md`,
  especially its `description`; try one case first by adding `--case <name> --runs 1` to the eval command. Each case
  runs 3 times with and without the plugin; a full run costs a few dollars of API usage. The cases run whatever
  `readtube` is first on `PATH` against live YouTube, so put the local build first (as in the command above); they are
  manual only, never in CI. Results go to `evals/results/` (ignored).
- **Brand.** `brand/icon.svg` is the master. After changing it, re-render the PNG (the plugin icon must be a PNG):
  `"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless=new --hide-scrollbars
  --default-background-color=00000000 --window-size=1024,1024 --screenshot="$PWD/brand/icon.png" "file://$PWD/brand/icon.svg"`.
  The marketing images beside it render the same way, each SVG to a PNG of the same name at the SVG's size (the
  logos keep the transparent background): `og` (GitHub social preview), `social-square` (social posts), `demo`
  (a terminal with real CLI output, keep it real) and `logo-light`/`logo-dark` (icon and wordmark for light and
  dark backgrounds). Their text is outlined from JetBrains Mono (OFL), so they render the same everywhere; new text
  must be outlined in the same font. GitHub has no API for the social preview: upload `og.png` by hand in the
  repository's Settings → General → Social preview.
- **YouTube changes** go into `src/youtube/config.rs`. Update the "last verified" date there and the live
  verification section of `docs/limitations.md` when you re-verify.

## Code style

- Rust edition 2024, minimum Rust 1.88. `rustfmt.toml`: hard tabs, line width 120.
- Clippy clean with `-D warnings`. No `unsafe`.
- Small composable functions. Module files are snake_case.
- English for identifiers, comments, docs, commits. Conventional commits (`feat:`, `fix:`, `chore:`, `ci:`, `docs:`).

## Testing

- `cargo test` never hits the network: tests run the CLI through `run(argv, io)` with the `Recorder` `CliIo` and the
  `Simulated` YouTube from `tests/common` (route specs for watch/player/timedtext requests; it records the requests).
- Fixtures in `tests/fixtures` are sanitized: keep only `playabilityStatus`, `captions` and `videoDetails`; replace
  `signature`, `ei` and `expire`; no IPs, visitor data or cookies. Check before committing new fixtures.
- Every bug fix gets a test. New YouTube response shapes get a fixture.
- `tests/live.rs` runs only with `READTUBE_LIVE=1`. Keep it small (YouTube rate-limits).

## Releasing

`scripts/version.sh <patch|minor|major|x.y.z>` (needs a clean tree and a `CHANGELOG.md` section for the new version;
bumps `Cargo.toml`, `Cargo.lock` and `.claude-plugin/plugin.json`, commits `x.y.z` and tags `vx.y.z`, annotated) →
`git push --follow-tags`. The tag triggers `.github/workflows/publish.yml`: check that the tag matches `Cargo.toml`,
test, build the binaries on native runners (macOS arm64 and x64, Linux arm64 and x64 as static musl, Windows x64 with
a static C runtime), package `readtube-<target>.tar.gz` (Windows `.zip`) with the binary at the root, `SHA256SUMS`,
a GitHub Release with the version's `CHANGELOG.md` section, then render the Homebrew formula with
`scripts/homebrew-formula.sh` and push it to `OzzyCzech/homebrew-tap` with the `HOMEBREW_TAP_DEPLOY_KEY` deploy key.
Never publish or push tags unless the maintainer asks.
