# AGENTS.md

Guidance for AI coding agents and contributors working on ReadTube.

## What ReadTube is

A zero-dependency TypeScript library and CLI that retrieves **existing** YouTube captions through YouTube's unofficial
InnerTube API and formats them as text, Markdown, JSON, SRT or WebVTT. No audio/video downloads, no speech recognition,
no AI rewriting of transcripts.

Out of scope until a real use case needs it: web app, REST API, MCP server, database, caching in the library, auth,
a provider or plugin architecture inside the library, other video platforms, whole channels or playlists.

## Commands

```bash
bun install            # install dev dependencies (also builds dist/ via "prepare")
bun run test           # tsc --noEmit + unit tests – must pass before every commit
bun run format         # Biome format + lint (CI runs `biome ci`)
bun run test:smoke     # npm pack → install → run under Node.js, Bun, Deno + bin check
bun run test:live      # live YouTube tests – manual only, never in CI
bun run test:skill     # skill evals (claude plugin eval) – manual only, live YouTube, costs API usage
bun run build          # tsc → dist/ (ESM + .d.ts)
bun run compile:all    # standalone binaries for all targets → dist/bin/
bun run dev -- "URL"   # run the CLI from source
```

## Architecture

```text
src/
├── index.ts              public API (named exports only)
├── types.ts              public types – all times in seconds
├── errors.ts             ReadTubeError + ReadTubeErrorCode
├── version.ts            VERSION, synced from package.json by scripts/sync-version.ts
├── transcript.ts         getTranscript, getText, listTranscripts, getVideoMetadata, selectTrack
├── youtube/
│   ├── config.ts         every YouTube-specific constant (client version, URLs, markers)
│   ├── video-id.ts       parseVideoId – URL/ID validation
│   ├── client.ts         HTTP session, watch page → API key → player request, playability errors, metadata
│   ├── captions.ts       track extraction, original language, URL validation, json3/XML parsing, normalization
│   └── chapters.ts       chapters from the video description, by YouTube's rules
├── formatters/           text, markdown, json, srt, vtt + shared paragraphs/time helpers
└── cli/
    ├── index.ts          process wiring (argv, stdio, SIGINT, EPIPE, files, cache) – runtime-specific code
    ├── cache.ts          on-disk result cache (one file per entry, 3-day TTL) and its directory per platform
    └── run.ts            argument parsing (node:util parseArgs), output, exit codes; testable via run(argv, io)

.claude-plugin/           Claude Code plugin and marketplace manifests (plugin version synced from package.json)
skills/readtube/SKILL.md    agent skill: runs the CLI via `npx -y readtube@<version>`
llms-install.md           install and usage guide for other AI agents (points to the skill for the rules)
evals/                    `claude plugin eval` cases for the skill (prompt.md + graders/*.md per case)
brand/                    icon.svg (master) → icon.png (plugin icon); og, social-square, demo, logo-* images
docs/                     user docs: cli, library, transcripts (formats, languages), agents, limitations
```

Retrieval flow for one operation (one `Session`, at most 3 requests):

1. `parseVideoId` validates input; URLs are only ever built from the ID.
2. `GET https://www.youtube.com/watch?v=ID` → extract `INNERTUBE_API_KEY`; accept the consent wall once via a
   `CONSENT` cookie; CAPTCHA page → `IP_BLOCKED`.
3. `POST /youtubei/v1/player` with the ANDROID client context → playability check, captions, `videoDetails`.
4. Select a track (`selectTrack`), validate its `baseUrl` (must be `https://www.youtube.com/api/timedtext`),
   request `fmt=json3` (plus `tlang` for translations), parse JSON or fall back to XML.

## Constraints

- **Core is runtime-agnostic.** Nothing outside `src/cli/` may use `node:*`, `Bun.*`, `Deno.*` or `process`.
  A unit test enforces this.
- **The CLI uses only the public API** (`../index.js`). A unit test enforces this.
- **No runtime dependencies.** Dev dependencies only.
- **SSRF safety.** Never fetch a user-supplied URL. Never fetch a URL from a YouTube response without validating its
  origin and path.
- **No circumvention.** No CAPTCHA solving, PO-token generation, IP rotation or sign-in. Detect and report instead.
- **Bounded retries.** Only network errors and HTTP 5xx are retried (`retries`, default 2, exponential backoff).
  Never retry HTTP 429 or permanent errors.
- **Don't fabricate.** Omit metadata YouTube does not provide. Never return a language that was not requested, never
  translate silently.
- **Errors** are always `ReadTubeError` with a `ReadTubeErrorCode`; keep `cause`, `videoId`, `status` where known.
  New failure modes get a code mapping in `src/cli/run.ts` (`EXIT_BY_CODE`) and a row in the error table of
  `docs/library.md`.
- **Cache.** Only the CLI caches: `run.ts` gets a `Cache` through `CliIo` (absent means off, as in tests), and
  `cache.ts` stores it on disk. The key holds the version, the video ID and every option that selects the track;
  formatting options are not part of it. Failures are never cached, and any cache error counts as a miss.
  Unit tests never touch the real cache directory.
- **Several videos** are fetched one after another, never in parallel, and a block (exit 4) stops the rest.
  One video must produce exactly the output it did before.
- **The skill and the docs follow the CLI.** When flags, formats or exit codes change, update
  `skills/readtube/SKILL.md`, `llms-install.md` and `docs/cli.md`.
  Biome skips SKILL.md because its formatter breaks the YAML frontmatter. Claude Code caches installed plugins by
  the `plugin.json` version, so skill changes reach users with the next release. The skill runs the CLI of the same
  version (`npx -y readtube@<version>`, written by `scripts/sync-version.ts`), never `@latest`: npx caches
  a tag as a semver range of the version it first installed, so after a minor release it kept running the old CLI.
- **Skill evals.** `evals/` holds `claude plugin eval` cases: when the skill triggers (and when it must not) and how
  it behaves (timestamps for quotes, no `--translate`, missing captions). Run `bun run test:skill` after changing
  `SKILL.md`, especially its `description`; try one case first with `-- --case <name> --runs 1`. Each case runs
  3 times with and without the plugin; a full run costs a few dollars of API usage. The cases run the published CLI
  version that the skill names against live YouTube, so they are manual only, never in CI. Results go to
  `evals/results/` (ignored).
- **Brand.** `brand/icon.svg` is the master. After changing it, re-render the PNG (the plugin icon must be a PNG):
  `"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless=new --hide-scrollbars
  --default-background-color=00000000 --window-size=1024,1024 --screenshot="$PWD/brand/icon.png" "file://$PWD/brand/icon.svg"`.
  The marketing images beside it render the same way, each SVG to a PNG of the same name at the SVG's size (the
  logos keep the transparent background): `og` (GitHub social preview), `social-square` (social posts), `demo`
  (a terminal with real CLI output, keep it real) and `logo-light`/`logo-dark` (icon and wordmark for light and
  dark backgrounds). Their text is outlined from JetBrains Mono (OFL), so they render the same everywhere; new text
  must be outlined in the same font. GitHub has no API for the social preview: upload `og.png` by hand in the
  repository's Settings → General → Social preview.
- **YouTube changes** go into `src/youtube/config.ts`. Update the "last verified" date there and the live
  verification section of `docs/limitations.md` when you re-verify.

## Code style

- TypeScript strict via `@ozzyczech/tsconfig` (`nodenext`, `erasableSyntaxOnly` – no enums, no parameter properties,
  `noUncheckedIndexedAccess`). Relative imports use `.js` extensions.
- Biome: tabs, double quotes, line width 100, organized imports.
- Small composable functions; the only class is `ReadTubeError`. kebab-case file names.
- English for identifiers, comments, docs, commits. Conventional commits (`feat:`, `fix:`, `chore:`, `ci:`, `docs:`).

## Testing

- `bun:test`; unit tests live in `tests/unit`, never hit the network, and use `tests/helpers.ts` (`youtube()` mock
  routes watch/player/timedtext requests and records calls).
- Fixtures in `tests/fixtures` are sanitized: keep only `playabilityStatus`, `captions` and `videoDetails`; replace
  `signature`, `ei` and `expire`; no IPs, visitor data or cookies. Check before committing new fixtures.
- Every bug fix gets a test. New YouTube response shapes get a fixture.
- `tests/integration/live.test.ts` runs only with `READTUBE_LIVE=1`. Keep it small (YouTube rate-limits).
- `tests/smoke/smoke.mjs` must stay runtime-agnostic (no `node:` imports) – it runs under Node.js, Bun and Deno.

## Releasing

`npm version <patch|minor|major>` (syncs `src/version.ts`, `.claude-plugin/plugin.json` and the pinned npx commands
in the files that `scripts/version-pin.ts` lists) → `git push --follow-tags`. The tag triggers
`.github/workflows/publish.yml`: test, compile binaries, `npm publish --provenance` (trusted publishing, no token;
skipped when the version is already on npm), GitHub Release with archives, `SHA256SUMS` and the version's
`CHANGELOG.md` section, then the Homebrew formula (`scripts/homebrew-formula.ts`) pushed to `OzzyCzech/homebrew-tap`
with the `HOMEBREW_TAP_DEPLOY_KEY` deploy key. Trusted publishing is configured on npm (see `CONTRIBUTING.md`); a release needs
a `CHANGELOG.md` section for its version.
Never publish or push tags unless the maintainer asks.
