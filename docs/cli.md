# CLI reference

[ReadTube](../README.md) › CLI

```text
readtube <url-or-id>... [options]
echo <url-or-id> | readtube [options]
```

## Options

| Option                 | Description                                                                              |
| ---------------------- | ---------------------------------------------------------------------------------------- |
| `--md, --markdown`     | Markdown with the title, video details and chapters                                      |
| `--json`               | Complete structured data                                                                 |
| `--srt`, `--vtt`       | Subtitles, one video per file                                                            |
| `-t, --timestamps`     | Timestamps in text and Markdown                                                          |
| `-o, --output <path>`  | Write to a file or a [directory](#files); `.md`, `.json`, `.srt`, `.vtt` pick the format |
| `-l, --lang <codes>`   | Preferred languages in order, comma-separated or repeated                                |
| `-g, --generated-only` | Only use automatically generated captions                                                |
| `--list`               | List the available caption tracks instead of the transcript                              |
| `--metadata`           | Print the video details instead of the transcript                                        |
| `--timeout <seconds>`  | Give up after this many seconds (default: 30)                                            |
| `--no-cache`           | Fetch from YouTube again instead of using a cached result                                |
| `-v, --verbose`        | Log requests and the selected track to standard error                                    |
| `-h, --help`           | Show help                                                                                |
| `-V, --version`        | Show the version                                                                         |

Without a format option the output is plain text. A format option wins over the extension of `--output`, and
`--list` and `--metadata` take `--json` (and `--metadata` also `--md`). How formats look and how the language is
chosen: [Transcripts](transcripts.md).

Video IDs that start with `-` work as they are (`readtube -abcdefghij`) or after `--`.

## Standard output and errors

ReadTube writes only the requested data to standard output, so it composes with other tools:

```bash
readtube "URL" | pbcopy
readtube "URL" > transcript.txt
readtube "URL" --json | jq '.segments | length'
readtube "URL" --md | claude -p "Summarize this video"
```

Errors go to standard error as `readtube: <message> [ERROR_CODE]` (the codes are listed in
[Library › Errors](library.md#errors)), and the exit code tells what happened:

| Exit code | Meaning                                                             |
| --------- | ------------------------------------------------------------------- |
| `0`       | Success                                                             |
| `1`       | Unexpected error                                                    |
| `2`       | Invalid usage or video URL/ID                                       |
| `3`       | Video, captions or language not available, or age-restricted        |
| `4`       | Blocked by YouTube: bot check, rate limit, PO token or consent page |
| `5`       | Network error or timeout                                            |
| `6`       | Unexpected response from YouTube (the API may have changed)         |
| `130`     | Interrupted (Ctrl+C)                                                |

## Several videos

Pass several URLs or IDs, or one per line on standard input. ReadTube checks them all first, then fetches them one
after another. Text output puts `==> title (URL) <==` before each video, Markdown separates them with `---`, and JSON
becomes an array. SRT and WebVTT take one video at a time, unless `--output` is a directory.

When a video fails, its error names it (`readtube: VIDEO_ID: <message> [CODE]`), the other videos are still printed,
and the exit code is that of the first failure. A block by YouTube (exit code `4`) or Ctrl+C stops the remaining
videos, because further requests would make the block worse.

## Files

`--output <file>` writes everything to that file, several videos too. When `--output` is a directory, each video
gets a file of its own, named after the video's title, with the extension of the format:

```bash
readtube "URL" --md -o ~/Downloads/          # ~/Downloads/Me at the zoo.md
readtube "URL1" "URL2" --srt -o subtitles/   # one .srt file per video
```

- A path ending in `/` is always a directory and is created when missing; an existing directory works without it.
- The name of the directory picks no format: without a format option, the files are plain text (`.txt`).
- The title loses what file systems refuse or would misread: `/ \ : * ? " < > |`, control characters, leading
  dots and trailing dots and spaces. Long titles are cut to 200 bytes. A video without a usable title is named after
  its ID.
- Two videos with the same title in one call get `Title.md` and `Title (2).md`. A file left from an earlier call
  is replaced, so fetching a video again refreshes its file.
- ReadTube prints the path of each file it wrote, one per line, and nothing else on standard output.
- A directory takes transcripts only: `--list` and `--metadata` need a file name.

## Cache

The CLI keeps each result for 3 days, so asking about the same video again (in another format, with timestamps…)
sends no requests to YouTube. Failures are never cached. The cache holds the video IDs and transcripts you fetched, in
`~/Library/Caches/readtube` on macOS, `%LOCALAPPDATA%\readtube\Cache` on Windows and `$XDG_CACHE_HOME/readtube` or
`~/.cache/readtube` elsewhere.

- `--no-cache` fetches again and replaces the cached result.
- `READTUBE_CACHE_DIR=<dir>` moves the cache.
- `READTUBE_NO_CACHE=1` turns it off: nothing is read or written.

The library does not cache.

## Proxies

The CLI honors `HTTPS_PROXY`, `HTTP_PROXY` and `NO_PROXY` under Bun, Deno and Node.js 24.14+ or 25.4+. On older
Node.js versions, also set `NODE_USE_ENV_PROXY=1`.
