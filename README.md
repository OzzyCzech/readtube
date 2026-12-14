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
| Summarize a video or ask an AI about it       | `readtube "URL" --md`, then give it to the AI ([examples](#-ai-agents))              |
| Quote what was said, with links to the moment | `readtube "URL" --md --timestamps`                                                   |
| Download subtitles                            | `readtube "URL" --output subtitles.srt`                                              |
| Save transcripts to a folder, named by title  | `readtube "URL1" "URL2" --md --output ~/Downloads/`                                  |
| See which caption languages a video has       | `readtube "URL" --list`                                                              |
| Get the title, channel, duration and chapters | `readtube "URL" --metadata`                                                          |
| Read several videos at once                   | `readtube "URL1" "URL2" --md`                                                        |
| Let Claude Code read videos for you           | [Claude Code plugin](#claude-code-plugin)                                            |
| Let another AI agent use it                   | [`llms-install.md`](https://github.com/OzzyCzech/readtube/blob/main/llms-install.md) |
| Use transcripts in your own code              | [Library](#-library)                                                                 |

## Features

- **📝 Agent-friendly output** – plain text and Markdown built for LLM context windows, plus JSON, SRT and WebVTT
- **🌍 Predictable language selection** – original language by default, ordered preferences, manual vs. automatic
  captions
- **🧹 Clean text** – HTML entities decoded, formatting tags removed, whitespace normalized, duplicated cues merged
- **🛑 Typed errors** – machine-readable error codes for every failure, with actionable messages
- **🔒 Safe for servers** – never fetches user-supplied URLs; requests are built from a validated video ID
- **🚀 Zero dependencies** – native `fetch`, works in Node.js, Bun and Deno
- **⌨️ Unix-friendly CLI** – stdout for data, stderr for diagnostics, meaningful exit codes, a local cache, standalone
  binaries

## 📦 Installation

```bash
npm install --global readtube          # the readtube command (Node.js 22 or later)
brew install ozzyczech/tap/readtube    # standalone executable for macOS and Linux, no Node.js needed
npm install readtube                   # the library (or yarn add, pnpm add, bun add)
```

Or run it without installing:

```bash
npx readtube@0.6.0 "https://youtu.be/jNQXAC9IVRw"
bunx readtube@0.6.0 "https://youtu.be/jNQXAC9IVRw"
```

Keep the exact version: npx can keep running a cached older version when you leave it out or use a tag such as
`@latest`. Standalone executables for macOS, Linux and Windows are attached to each
[GitHub Release](https://github.com/OzzyCzech/readtube/releases). Coming from Captio? See the
[0.3.0 changelog](https://github.com/OzzyCzech/readtube/blob/main/CHANGELOG.md#030---2026-12-07).

## 🚀 Quick start

```bash
readtube "https://www.youtube.com/watch?v=jNQXAC9IVRw"
```

```text
All right, so here we are, in front of the elephants the cool thing about these guys is that they have really...
really really long trunks and that's cool (baaaaaaaaaaahhh!!) and that's pretty much all there is to say
```

## ⌨️ CLI

```bash
readtube "YOUTUBE_URL"                        # plain text in the original language
readtube "VIDEO_ID"                           # a bare 11-character video ID works too
readtube "URL" --lang cs,en                   # ordered preferences: Czech, otherwise English
readtube "URL" --md                           # Markdown with title, author, language… and chapters
readtube "URL" --json                         # complete structured transcript
readtube "URL" --srt                          # SubRip subtitles (or --vtt for WebVTT)
readtube "URL" --timestamps                   # one "[mm:ss] text" line per caption
readtube "URL" --list                         # available caption tracks
readtube "URL" --metadata                     # video details instead of the transcript
readtube "URL" --output transcript.md         # write to a file; format inferred from the extension
readtube "URL" --md --output ~/Downloads/     # into a directory: "Video title.md", one file per video
readtube "URL1" "URL2" --md                   # several videos, one after another
echo "URL" | readtube                         # read URLs from standard input, one per line
```

Data goes to standard output and errors to standard error as `readtube: <message> [ERROR_CODE]`, with an exit code
that tells what happened. Results are cached for 3 days, so asking about the same video again sends no requests.

- **[CLI reference](https://github.com/OzzyCzech/readtube/blob/main/docs/cli.md)** – all options, exit codes,
  several videos, the cache and proxies
- **[Transcripts](https://github.com/OzzyCzech/readtube/blob/main/docs/transcripts.md)** – what each format looks
  like, chapters, and how the language is chosen

## 📚 Library

```typescript
import { formatTranscript, getTranscript } from "readtube";

const transcript = await getTranscript("https://youtu.be/jNQXAC9IVRw", { languages: ["cs", "en"] });
const markdown = formatTranscript(transcript, "markdown");
```

- **[Library reference](https://github.com/OzzyCzech/readtube/blob/main/docs/library.md)** – functions, options,
  data types and error codes

## 🤖 AI agents

Markdown gives an agent the transcript plus the context to cite it:

```bash
readtube "URL" --md | claude -p "Summarize this video in five bullet points"
readtube "URL" --md --timestamps | claude -p "Where does the speaker talk about pricing? Cite timestamps."
```

### Claude Code plugin

This repository is also a [Claude Code](https://claude.com/product/claude-code) plugin. Its `readtube` skill lets Claude
read YouTube videos: share a link, ask a question, and Claude fetches the transcript itself and answers from it. It
only needs Node.js 22 or later. Type in Claude Code, then start a new session:

```text
/plugin marketplace add OzzyCzech/readtube
/plugin install readtube@readtube
```

- **[AI agents](https://github.com/OzzyCzech/readtube/blob/main/docs/agents.md)** – using, updating and removing the
  plugin, the skill without the plugin, and ReadTube in your own agent
- **[`llms-install.md`](https://github.com/OzzyCzech/readtube/blob/main/llms-install.md)** – install and usage guide
  for other AI agents

## ⚠️ Limitations

ReadTube cannot transcribe audio, does not sign in (no age-restricted or private videos) and does not get around
YouTube's bot checks, which often block cloud and datacenter IPs. YouTube currently refuses machine translations.

- **[Limitations and compatibility](https://github.com/OzzyCzech/readtube/blob/main/docs/limitations.md)** – details,
  supported runtimes, and what has been verified against live YouTube

## 📜 License and attribution

[MIT](https://github.com/OzzyCzech/readtube/blob/main/LICENSE) © Roman Ožana. Contributions are welcome; see
[CONTRIBUTING.md](https://github.com/OzzyCzech/readtube/blob/main/CONTRIBUTING.md).

ReadTube's YouTube retrieval logic is derived from
[youtube-transcript-api](https://github.com/jdepoix/youtube-transcript-api) by Jonas Depoix (MIT). Its license notice
is included in [LICENSE](https://github.com/OzzyCzech/readtube/blob/main/LICENSE). ReadTube is not affiliated with
YouTube or Google.
