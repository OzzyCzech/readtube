<div align="center">

<img src="brand/icon.svg" alt="" width="160" height="160">

# ReadTube

**YouTube transcript and subtitle downloader for humans and AI agents.**

[![NPM Downloads](https://img.shields.io/npm/dm/readtube?style=for-the-badge)](https://www.npmjs.com/package/readtube)
[![NPM Version](https://img.shields.io/npm/v/readtube?style=for-the-badge)](https://www.npmjs.com/package/readtube)
[![NPM License](https://img.shields.io/npm/l/readtube?style=for-the-badge)](https://github.com/OzzyCzech/readtube/blob/main/LICENSE)
[![Last Commit](https://img.shields.io/github/last-commit/OzzyCzech/readtube?style=for-the-badge)](https://github.com/OzzyCzech/readtube/commits/main)
[![GitHub Workflow Status](https://img.shields.io/github/actions/workflow/status/OzzyCzech/readtube/main.yml?style=for-the-badge)](https://github.com/OzzyCzech/readtube/actions)

</div>

ReadTube is a TypeScript library and CLI that retrieves the **existing captions** of YouTube videos — manually created
subtitles and YouTube's automatically generated ones — and turns them into clean text, Markdown, JSON, SRT or WebVTT.

It is free and runs on your machine: no account, no API key and no AI in between. ReadTube does **not** transcribe
audio. It never downloads video or audio and does no speech recognition: if a video has no captions on YouTube, it says
so instead of guessing.

> [!WARNING]
> ReadTube uses YouTube's unofficial, undocumented interfaces (the InnerTube API used by YouTube's own apps). They can
> change at any time without notice, and ReadTube may stop working until it is updated.

## 🎯 What it's for

| You want to…                                  | Run                                                                                  |
| --------------------------------------------- | ------------------------------------------------------------------------------------ |
| Summarize a video or ask an AI about it       | `readtube "URL" --format markdown`, then give it to the AI ([examples](#-ai-agents)) |
| Quote what was said, with links to the moment | `readtube "URL" --format markdown --timestamps`                                      |
| Download subtitles                            | `readtube "URL" --format srt --output subtitles.srt`                                 |
| See which caption languages a video has       | `readtube "URL" --list`                                                              |
| Get the title, channel, duration and chapters | `readtube "URL" --metadata`                                                          |
| Let Claude Code read videos for you           | [Claude Code plugin](#claude-code-plugin)                                            |
| Let another AI agent use it                   | [`llms-install.md`](llms-install.md)                                                 |
| Use transcripts in your own code              | [Library](#-library)                                                                 |

## Features

- **📝 Agent-friendly output** – plain text and Markdown built for LLM context windows, plus JSON, SRT and WebVTT
- **🌍 Predictable language selection** – original language by default, ordered preferences, manual vs. automatic
  captions
- **🧹 Clean text** – HTML entities decoded, formatting tags removed, whitespace normalized, duplicated cues merged
- **🛑 Typed errors** – machine-readable error codes for every failure, with actionable messages
- **🔒 Safe for servers** – never fetches user-supplied URLs; requests are built from a validated video ID
- **🚀 Zero dependencies** – native `fetch`, works in Node.js, Bun and Deno
- **⌨️ Unix-friendly CLI** – stdout for data, stderr for diagnostics, meaningful exit codes, standalone binaries

## 📦 Installation

```bash
npm install readtube
```

```bash
yarn add readtube
```

```bash
pnpm add readtube
```

```bash
bun add readtube
```

Install the `readtube` command globally:

```bash
npm install --global readtube
```

Or run it without installing:

```bash
npx readtube@0.4.0 "https://youtu.be/jNQXAC9IVRw"
bunx readtube@0.4.0 "https://youtu.be/jNQXAC9IVRw"
```

Keep the exact version: npx can keep running a cached older version when you leave it out or use a tag such as
`@latest`.

On macOS and Linux, install the standalone executable (no Node.js or Bun required) with
[Homebrew](https://brew.sh):

```bash
brew install ozzyczech/tap/readtube
```

Standalone executables for macOS, Linux and Windows are also attached to each
[GitHub Release](https://github.com/OzzyCzech/readtube/releases).

### Migrating from Captio

ReadTube was called Captio until version 0.3.0. The library and the CLI work as before under the new names:

- **npm:** replace `@ozzyczech/captio` with `readtube`, and the `captio` command with `readtube`.
- **Library:** `CaptioError` → `ReadTubeError`, `isCaptioError` → `isReadTubeError`, `CaptioErrorCode` →
  `ReadTubeErrorCode`, `CaptioErrorOptions` → `ReadTubeErrorOptions`.
- **Homebrew:** Homebrew trusts a tap's formulae by name, so trust the new name once; the upgrade then replaces
  `captio` with `readtube`:

  ```bash
  brew trust --formula ozzyczech/tap/readtube
  brew update && brew upgrade captio
  ```

- **Claude Code plugin:** remove the old plugin and its marketplace, then
  [install ReadTube](#claude-code-plugin):

  ```bash
  claude plugin uninstall captio@captio
  claude plugin marketplace remove captio
  ```

## 🚀 Quick start

```bash
readtube "https://www.youtube.com/watch?v=jNQXAC9IVRw"
```

```text
All right, so here we are, in front of the elephants the cool thing about these guys is that they have really...
really really long trunks and that's cool (baaaaaaaaaaahhh!!) and that's pretty much all there is to say
```

```typescript
import { getText } from "readtube";

const text = await getText("https://youtu.be/jNQXAC9IVRw");
```

## ⌨️ CLI

```bash
readtube "YOUTUBE_URL"                        # plain text in the original language
readtube "VIDEO_ID"                           # a bare 11-character video ID works too
readtube "URL" --lang en                      # a specific language
readtube "URL" --lang cs,en                   # ordered preferences: Czech, otherwise English
readtube "URL" --format markdown              # Markdown with title, author, language… and chapters
readtube "URL" --format json                  # complete structured transcript
readtube "URL" --format srt                   # SubRip subtitles
readtube "URL" --format vtt                   # WebVTT subtitles
readtube "URL" --timestamps                   # one "[mm:ss] text" line per caption
readtube "URL" --generated-only               # only automatic captions
readtube "URL" --translate de                 # YouTube machine translation (see limitations)
readtube "URL" --list                         # available caption tracks
readtube "URL" --metadata                     # video details instead of the transcript
readtube "URL" --output transcript.md         # write to a file; format inferred from the extension
readtube "URL1" "URL2" --format markdown      # several videos, one after another
echo "URL" | readtube                         # read URLs from standard input, one per line
readtube "URL" --no-cache                     # fetch again instead of using the cached result
```

| Option                 | Description                                                   |
| ---------------------- | ------------------------------------------------------------- |
| `-l, --lang <codes>`   | Preferred languages in order, comma-separated or repeated     |
| `-f, --format <fmt>`   | `text` (default), `markdown`, `json`, `srt`, `vtt`            |
| `-t, --timestamps`     | Timestamps in text and Markdown output                        |
| `--no-header`          | Markdown without the video details header                     |
| `--no-chapters`        | Markdown without the video's chapter headings                 |
| `-g, --generated-only` | Only use automatically generated captions                     |
| `--prefer-generated`   | Prefer automatic captions over manual ones                    |
| `--translate <code>`   | Translate into a language using YouTube's machine translation |
| `--list`               | List the available caption tracks (`--format json` for JSON)  |
| `--metadata`           | Print video details (`--format json` or `markdown` supported) |
| `-o, --output <file>`  | Write to a file instead of standard output                    |
| `--timeout <seconds>`  | Give up after this many seconds (default: 30)                 |
| `--no-cache`           | Fetch from YouTube again instead of using a cached result     |
| `-v, --verbose`        | Log requests and the selected track to standard error         |
| `-h, --help`           | Show help                                                     |
| `-V, --version`        | Show the version                                              |

ReadTube writes only the requested data to standard output, so it composes with other tools:

```bash
readtube "URL" | pbcopy
readtube "URL" > transcript.txt
readtube "URL" --format json | jq '.segments | length'
readtube "URL" --format markdown | claude -p "Summarize this video"
```

Errors go to standard error as `readtube: <message> [ERROR_CODE]`, and the exit code tells what happened:

| Exit code | Meaning                                                                   |
| --------- | ------------------------------------------------------------------------- |
| `0`       | Success                                                                   |
| `1`       | Unexpected error                                                          |
| `2`       | Invalid usage or video URL/ID                                             |
| `3`       | Video, captions, language or translation not available, or age-restricted |
| `4`       | Blocked by YouTube: bot check, rate limit, PO token or consent page       |
| `5`       | Network error or timeout                                                  |
| `6`       | Unexpected response from YouTube (the API may have changed)               |
| `130`     | Interrupted (Ctrl+C)                                                      |

Video IDs that start with `-` work as they are (`readtube -abcdefghij`) or after `--`.

### Several videos

Pass several URLs or IDs, or one per line on standard input. ReadTube checks them all first, then fetches them one
after another. Text output puts `==> title (URL) <==` before each video, Markdown separates them with `---`, and JSON
becomes an array. SRT and WebVTT take one video at a time.

When a video fails, its error names it (`readtube: VIDEO_ID: <message> [CODE]`), the other videos are still printed,
and the exit code is that of the first failure. A block by YouTube (exit code `4`) or Ctrl+C stops the remaining
videos, because further requests would make the block worse.

### Cache

The CLI keeps each result for 3 days, so asking about the same video again (in another format, with timestamps…)
sends no requests to YouTube. Failures are never cached. The cache holds the video IDs and transcripts you fetched, in
`~/Library/Caches/readtube` on macOS, `%LOCALAPPDATA%\readtube\Cache` on Windows and `$XDG_CACHE_HOME/readtube` or
`~/.cache/readtube` elsewhere.

- `--no-cache` fetches again and replaces the cached result.
- `READTUBE_CACHE_DIR=<dir>` moves the cache.
- `READTUBE_NO_CACHE=1` turns it off: nothing is read or written.

The library does not cache.

## 📚 Library

```typescript
import {
	getTranscript,
	getText,
	listTranscripts,
	getVideoMetadata,
	formatTranscript,
	parseVideoId,
} from "readtube";

// Transcript with structured segments, in Czech or else English
const transcript = await getTranscript(url, { languages: ["cs", "en"] });

// Plain text (original language)
const text = await getText(url);

// Available caption tracks
const tracks = await listTranscripts(url);

// Title, author, duration…
const metadata = await getVideoMetadata(url);

// Formatting is independent of retrieval: fetch once, render many times
const markdown = formatTranscript(transcript, "markdown");
const srt = formatTranscript(transcript, "srt");

// Validate input without any request
const id = parseVideoId("https://youtu.be/jNQXAC9IVRw?t=5"); // "jNQXAC9IVRw"
```

### Functions

| Function                                          | Returns                      | Requests |
| ------------------------------------------------- | ---------------------------- | -------- |
| `getTranscript(input, options?)`                  | `Promise<Transcript>`        | 3        |
| `getText(input, options?)`                        | `Promise<string>`            | 3        |
| `listTranscripts(input, options?)`                | `Promise<TranscriptTrack[]>` | 2        |
| `getVideoMetadata(input, options?)`               | `Promise<VideoMetadata>`     | 2        |
| `formatTranscript(transcript, format?, options?)` | `string`                     | 0        |
| `parseVideoId(input)`                             | `string`                     | 0        |

`input` is a YouTube URL (watch, `youtu.be`, Shorts, embed, live, with or without extra parameters) or a video ID.
Each operation fetches the video information once and reuses it.

### Options

```typescript
interface TranscriptOptions {
	languages?: string[]; // language codes in order of preference
	preferGenerated?: boolean; // prefer automatic over manual captions
	generatedOnly?: boolean; // only automatic captions
	translateTo?: string; // machine-translate into this language
	timeout?: number; // whole operation, in milliseconds (default 30000)
	signal?: AbortSignal; // cancellation
	fetch?: typeof fetch; // custom fetch, e.g. with a proxy agent
	retries?: number; // retries for network errors and HTTP 5xx (default 2)
}

interface FormatOptions {
	timestamps?: boolean; // text and markdown: one timestamped line per segment
	metadata?: boolean; // markdown: include the header (default true)
	chapters?: boolean; // markdown: chapter headings, when the video has chapters (default true)
}
```

`listTranscripts` and `getVideoMetadata` accept `timeout`, `signal`, `fetch` and `retries`; `getText` also accepts
`timestamps`.

### Data

All times are in **seconds** (fractional, millisecond precision).

```typescript
interface Transcript {
	video: VideoMetadata;
	language: string; // "English" (target language when translated)
	languageCode: string; // "en"
	isGenerated: boolean; // automatic speech recognition captions
	isTranslated: boolean; // machine-translated by YouTube
	translatedFrom?: string; // source language code, when translated
	segments: TranscriptSegment[];
}

interface TranscriptSegment {
	text: string; // normalized caption text
	start: number; // seconds from the start of the video
	duration: number; // seconds on screen (automatic captions often overlap)
}

interface TranscriptTrack {
	language: string; // "Czech"
	languageCode: string; // "cs"
	isGenerated: boolean;
	isTranslatable: boolean;
	translationLanguages: string[];
}

interface VideoMetadata {
	id: string;
	url: string; // canonical watch URL
	title?: string;
	author?: string;
	channelId?: string;
	duration?: number; // seconds
	thumbnail?: string;
	description?: string;
	chapters?: Chapter[]; // from the description, see Chapters below
}

interface Chapter {
	title: string;
	start: number; // seconds from the start of the video
}
```

Fields YouTube does not report are left out, never guessed.

### Errors

Every failure is a `ReadTubeError` with a machine-readable `code`:

```typescript
import { getTranscript, isReadTubeError } from "readtube";

try {
	await getTranscript(url, { languages: ["cs"] });
} catch (error) {
	if (isReadTubeError(error, "LANGUAGE_NOT_AVAILABLE")) {
		console.log("Available:", error.availableLanguages);
	} else if (isReadTubeError(error, "RATE_LIMITED")) {
		console.log("Retry after", error.retryAfter, "seconds");
	} else {
		throw error;
	}
}
```

| Code                        | Meaning                                                                  |
| --------------------------- | ------------------------------------------------------------------------ |
| `INVALID_VIDEO_ID`          | Not a video ID or a supported YouTube URL                                |
| `VIDEO_UNAVAILABLE`         | Video removed, private, region-blocked or otherwise unplayable           |
| `TRANSCRIPTS_DISABLED`      | The video has no captions                                                |
| `TRANSCRIPT_NOT_FOUND`      | Captions exist, but none of the requested type (`generatedOnly`)         |
| `LANGUAGE_NOT_AVAILABLE`    | None of the requested languages exists (`availableLanguages` lists them) |
| `TRANSLATION_NOT_AVAILABLE` | The translation is not offered or YouTube refused it                     |
| `AGE_RESTRICTED`            | YouTube requires sign-in; ReadTube does not sign in                      |
| `CONSENT_REQUIRED`          | A cookie consent page could not be accepted automatically                |
| `IP_BLOCKED`                | YouTube's bot check or CAPTCHA blocked the request                       |
| `RATE_LIMITED`              | HTTP 429; `retryAfter` holds the `Retry-After` value in seconds          |
| `PO_TOKEN_REQUIRED`         | The caption URL needs a Proof of Origin token                            |
| `NETWORK_ERROR`             | Network failure or unexpected HTTP status (`status`)                     |
| `TIMEOUT`                   | The operation exceeded `timeout`                                         |
| `ABORTED`                   | Cancelled through `signal`                                               |
| `INVALID_RESPONSE`          | Empty or malformed response                                              |
| `API_CHANGED`               | The response no longer has the expected structure                        |

The original error is kept in `error.cause`. Network errors and HTTP 5xx responses are retried up to `retries` times
with exponential backoff; HTTP 429 and permanent errors are never retried.

## 📄 Output formats

| Format     | Description                                                                                                                                        |
| ---------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| `text`     | Readable paragraphs without metadata. With `timestamps`: one `[mm:ss] text` line per caption.                                                      |
| `markdown` | Title, source, author, duration, language and caption type, then the transcript. With `timestamps`: list items linking to the moment in the video. |
| `json`     | The complete `Transcript` object.                                                                                                                  |
| `srt`      | SubRip subtitles. Overlapping automatic captions are cut at the next cue.                                                                          |
| `vtt`      | WebVTT subtitles with escaped cue text.                                                                                                            |

```markdown
# Me at the zoo

- Source: https://www.youtube.com/watch?v=jNQXAC9IVRw
- Author: jawed
- Duration: 00:19
- Language: English (en)
- Transcript: Manually created

## Transcript

All right, so here we are, in front of the elephants the cool thing about these guys is…
```

Text is normalized but never rewritten or summarized. Paragraphs break on speaker changes (`>>`), pauses of two seconds
or more, and at sentence ends once a paragraph is long. A cue that repeats the previous text at the same start time
(an artifact of animated captions) is dropped; identical text at any other time is kept, because people do repeat
themselves and automatic captions overlap all the time.

### Chapters

When the creator lists chapters in the video description, ReadTube reads them by the rules YouTube uses to show them:
lines starting with a timestamp (`0:00`, `12:30` or `1:02:03`), the first at `0:00`, at least three, in ascending
order and each at least 10 seconds long. A description that does not meet them has no chapters; timestamps in prose
are never taken for chapters. YouTube's automatically generated chapters are not in the description and are not
supported.

Markdown then puts each chapter under a heading that links to its start, and paragraphs never cross a chapter
boundary (`--no-chapters` or `chapters: false` turns this off). JSON and `--metadata` include the `chapters` list.
Text, SRT and WebVTT are unchanged.

```markdown
## Transcript

### [00:00](https://www.youtube.com/watch?v=aircAruvnKk&t=0s) Introduction example

This is a 3. It's sloppily written and rendered at an extremely low resolution of 28x28 pixels…

### [01:07](https://www.youtube.com/watch?v=aircAruvnKk&t=67s) Series preview
```

## 🌍 Language selection

1. **No `languages`** – the video's original (spoken) language. For videos with several audio tracks (dubbing) it is
   the original audio track; otherwise the language of YouTube's automatic captions, which are generated from the
   audio. Manual captions in that language win over automatic ones. If the original language cannot be determined,
   YouTube's default track is used (it follows the interface language, which ReadTube sets to English).
2. **`languages: ['cs', 'en']`** – tried in order; the first language with any captions wins. Within one language,
   manual captions win unless `preferGenerated` is set.
3. **Regional variants** – `de` matches `de-DE`, `pt` matches `pt-BR`, and `en-US` matches `en`. Exact matches win;
   `pt-BR` never matches `pt-PT`.
4. **`generatedOnly`** – only automatic captions are considered.
5. **`translateTo: 'de'`** – a native German track is returned as-is if there is one. Otherwise the track selected by
   the rules above is machine-translated by YouTube, if YouTube offers that language (`translationLanguages`).

ReadTube never silently translates and never returns an unrelated language: if nothing matches, it throws
`LANGUAGE_NOT_AVAILABLE` with the available languages. `isGenerated` and `isTranslated` always tell what you got.

## 🤖 AI agents

Markdown gives an agent the transcript plus the context to cite it:

```bash
readtube "URL" --format markdown | claude -p "Summarize this video in five bullet points"
readtube "URL" --format markdown --timestamps | claude -p "Where does the speaker talk about pricing? Cite timestamps."
```

### Claude Code plugin

This repository is also a [Claude Code](https://claude.com/product/claude-code) plugin. Its `readtube` skill lets Claude read
YouTube videos: share a link, ask a question, and Claude fetches the transcript itself and answers from it. The skill
runs `npx -y readtube@<version>` with the CLI version it was released with, so the only requirement is
Node.js 22 or later; you do not install ReadTube separately, and updating the plugin updates the CLI.

**Install** – type in Claude Code:

```text
/plugin marketplace add OzzyCzech/readtube
/plugin install readtube@readtube
```

Claude Code 2.1.275 or later does both in one step: `/plugin install readtube --marketplace OzzyCzech/readtube`. Then
start a new session.

**Use** – paste a YouTube link and say what you want:

```text
Summarize https://youtu.be/jNQXAC9IVRw in five bullet points.
Where does the speaker in https://www.youtube.com/watch?v=VIDEO_ID talk about pricing? Cite timestamps.
Save the Czech subtitles of https://youtu.be/VIDEO_ID as subtitles.srt.
Which caption languages does https://youtu.be/VIDEO_ID have?
```

To call the skill explicitly, use `/readtube:readtube <url-or-id> [what to do]`, for example
`/readtube:readtube https://youtu.be/jNQXAC9IVRw summarize in one sentence`.

Claude picks the output for the task (Markdown, timestamped links for citations, SRT or WebVTT files), answers only
from the captions, and tells you when a video has none. The skill allows its own `npx` command, so Claude does not ask
for permission before each run.

**Update or remove** – in a terminal:

```bash
claude plugin update readtube@readtube     # takes effect after a restart
claude plugin uninstall readtube@readtube
```

**Without the plugin** – copy [`skills/readtube`](skills/readtube) to `~/.claude/skills/` and Claude Code loads it as
`/readtube`. Other agents that support skills in the `SKILL.md` format can use the same folder.

### Other agents

Agents with shell access can call the CLI directly; exit codes and `[ERROR_CODE]` messages on stderr make failures
easy to handle. [`llms-install.md`](llms-install.md) tells an agent how to install and use ReadTube. In your own agent
or tool server, use the library:

```typescript
import { formatTranscript, getTranscript, isReadTubeError } from "readtube";

export async function youtubeTranscriptTool({ url, language }: { url: string; language?: string }) {
	try {
		const transcript = await getTranscript(url, language ? { languages: [language] } : {});
		return formatTranscript(transcript, "markdown");
	} catch (error) {
		if (isReadTubeError(error)) return `Transcript unavailable (${error.code}): ${error.message}`;
		throw error;
	}
}
```

## ⚙️ Runtime compatibility

| Runtime         | Support                                                                                          |
| --------------- | ------------------------------------------------------------------------------------------------ |
| Node.js ≥ 22    | ✅ Library and CLI                                                                               |
| Bun             | ✅ Library and CLI, plus standalone executables via `bun build --compile`                        |
| Deno 2          | ✅ Library                                                                                       |
| Edge/serverless | Should work wherever `fetch`, `AbortSignal.timeout` and `AbortSignal.any` exist (not tested)     |
| Browsers        | ❌ YouTube does not send CORS headers, so browsers block the requests. Run ReadTube on a server. |

The core library uses only web-standard APIs. Runtime-specific code (arguments, streams, files, signals) lives in the
CLI entry point.

## ⚠️ Known limitations

- **Unofficial API.** ReadTube follows what YouTube's Android app does. When YouTube changes it, expect `API_CHANGED`,
  `PO_TOKEN_REQUIRED` or `INVALID_RESPONSE` until ReadTube is updated. YouTube-specific settings live in
  [`src/youtube/config.ts`](src/youtube/config.ts).
- **IP blocking.** YouTube often blocks cloud and datacenter IPs (`IP_BLOCKED`, `RATE_LIMITED`). ReadTube does not
  bypass CAPTCHAs or bot checks and does not rotate IPs. A custom `fetch` can route requests through a proxy you are
  allowed to use.
- **Proxies.** The CLI honors `HTTPS_PROXY`, `HTTP_PROXY` and `NO_PROXY` under Bun, Deno and Node.js 24.14+ or
  25.4+. On older Node.js versions, also set `NODE_USE_ENV_PROXY=1`. The library uses whatever `fetch` you give it.
- **Machine translation is currently refused.** As of December 2026, YouTube answers anonymous requests for
  auto-translated captions with HTTP 429, while the original captions download fine (also reported upstream in
  [youtube-transcript-api#572](https://github.com/jdepoix/youtube-transcript-api/issues/572)). ReadTube reports this as
  `TRANSLATION_NOT_AVAILABLE`. The list of languages YouTube offers for translation is also short (about 18).
- **No sign-in.** Age-restricted, private and members-only videos are not supported.
- **Live streams.** Captions of a stream that is still live are usually not available until it ends.
- **No speech recognition.** Videos without captions have no transcript.

### What has been verified against live YouTube

Verified on 2026-12-04 from a residential connection, using ReadTube itself (Bun live tests and the built CLI on
Node.js):

- Manual captions in the original language, automatic captions, explicit languages and regional fallback (`de` →
  `de-DE`), Czech videos with automatic captions only, auto-dubbed videos, track listing, metadata,
  text/Markdown/JSON/SRT/WebVTT output, stdin input, pipes closing early, timeout and Ctrl+C handling.
- Machine translation: refused with HTTP 429 and reported as `TRANSLATION_NOT_AVAILABLE`.

Tested with fixtures only: cookie consent pages, CAPTCHA pages, bot checks, age restrictions, unavailable videos,
PO-token caption URLs, rate limiting, retries, XML caption formats and successful machine translation. The fixtures are
sanitized excerpts of real responses or follow the structures documented by the reference implementation.

## 🛠️ Development

Requires [Bun](https://bun.sh) (version pinned in `package.json`).

```bash
bun install            # also builds dist/
bun run dev -- "URL"   # run the CLI from source
bun run test           # typecheck + unit tests (no network)
bun run test:live      # live tests against YouTube (manual only, ~20 requests)
bun run test:smoke     # pack, install and run under Node.js, Bun and Deno
bun run test:skill     # evals of the Claude Code skill (manual only, live YouTube, costs API usage)
bun run format         # Biome format + lint
bun run build          # ESM + declarations into dist/
bun run compile        # standalone executable for this machine: dist/bin/readtube
bun run compile:all    # executables for macOS, Linux and Windows (x64/arm64)
```

Unit tests use mocked `fetch` responses and sanitized fixtures in `tests/fixtures`; they never touch the network.
See [AGENTS.md](AGENTS.md) for architecture and conventions.

### Releasing

```bash
npm version patch      # bumps the version everywhere (package.json, plugin, pinned npx commands), commits, tags
git push --follow-tags # the publish workflow tests, publishes to npm and creates a GitHub Release with binaries
```

Before `npm version`, give the new version its section in `CHANGELOG.md`: the GitHub Release shows that section, and
the workflow stops without it.

The release workflow publishes with npm provenance through
[trusted publishing](https://docs.npmjs.com/trusted-publishers) (OIDC), so no npm token is stored in the repository.
This needs a one-time setup on npm before the first tagged release:

```bash
npm trust github readtube --file publish.yml --repository OzzyCzech/readtube --allow-publish
```

(or _Settings → Trusted publishing_ on npmjs.com). For a package that has never been published, npm expects the first
publish within two days of creating the configuration; alternatively publish the first version manually with
`npm publish --access public` and configure trusted publishing afterwards.

The release archives contain a single `readtube` binary each, plus `SHA256SUMS`. The workflow then renders the Homebrew
formula from them (`scripts/homebrew-formula.ts`) and pushes it to the tap
[OzzyCzech/homebrew-tap](https://github.com/OzzyCzech/homebrew-tap). That needs a deploy key with write access on the
tap whose private key is the `HOMEBREW_TAP_DEPLOY_KEY` secret of this repository; without the secret, the step only
warns.

The Claude Code plugin needs no separate publishing: Claude Code installs it straight from this repository's default
branch. People who already have it installed get skill changes only when the version in `.claude-plugin/plugin.json`
changes, which `npm version` does.

## 📜 License and attribution

[MIT](LICENSE) © Roman Ožana

ReadTube's YouTube retrieval logic is derived from
[youtube-transcript-api](https://github.com/jdepoix/youtube-transcript-api) by Jonas Depoix (MIT). Its license notice
is included in [LICENSE](LICENSE). ReadTube is not affiliated with YouTube or Google.
