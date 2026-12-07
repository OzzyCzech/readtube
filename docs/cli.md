# CLI reference

[ReadTube](../README.md) › CLI

```text
readtube <url-or-id>... [options]
echo <url-or-id> | readtube [options]
```

## Options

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

How formats look and how the language is chosen: [Transcripts](transcripts.md).

With `--output`, the format follows the file extension (`.md`, `.json`, `.srt`, `.vtt`, `.txt`) unless `--format`
says otherwise. Video IDs that start with `-` work as they are (`readtube -abcdefghij`) or after `--`.

## Standard output and errors

ReadTube writes only the requested data to standard output, so it composes with other tools:

```bash
readtube "URL" | pbcopy
readtube "URL" > transcript.txt
readtube "URL" --format json | jq '.segments | length'
readtube "URL" --format markdown | claude -p "Summarize this video"
```

Errors go to standard error as `readtube: <message> [ERROR_CODE]` (the codes are listed in
[Library › Errors](library.md#errors)), and the exit code tells what happened:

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

## Several videos

Pass several URLs or IDs, or one per line on standard input. ReadTube checks them all first, then fetches them one
after another. Text output puts `==> title (URL) <==` before each video, Markdown separates them with `---`, and JSON
becomes an array. SRT and WebVTT take one video at a time.

When a video fails, its error names it (`readtube: VIDEO_ID: <message> [CODE]`), the other videos are still printed,
and the exit code is that of the first failure. A block by YouTube (exit code `4`) or Ctrl+C stops the remaining
videos, because further requests would make the block worse.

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
