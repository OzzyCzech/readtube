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

Errors go to standard error as `readtube: <message> [ERROR_CODE]` (see [Error codes](#error-codes)), and the exit
code tells what happened:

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

Usage errors (an unknown option, an invalid value) have no code; they suggest `readtube --help` instead. With
`--verbose`, an error is followed by its cause, such as the underlying network error.

### Error codes

| Code                     | Exit  | Meaning                                                                       |
| ------------------------ | ----- | ----------------------------------------------------------------------------- |
| `INVALID_VIDEO_ID`       | `2`   | Not a video ID or a supported YouTube URL                                     |
| `VIDEO_UNAVAILABLE`      | `3`   | Video removed, private, region-blocked or otherwise unplayable                |
| `TRANSCRIPTS_DISABLED`   | `3`   | The video has no captions                                                     |
| `TRANSCRIPT_NOT_FOUND`   | `3`   | Captions exist, but no automatic ones (`--generated-only`)                    |
| `LANGUAGE_NOT_AVAILABLE` | `3`   | None of the requested languages exists; the message lists the available ones  |
| `AGE_RESTRICTED`         | `3`   | YouTube requires sign-in; ReadTube does not sign in                           |
| `CONSENT_REQUIRED`       | `4`   | A cookie consent page could not be accepted automatically                     |
| `IP_BLOCKED`             | `4`   | YouTube's bot check or CAPTCHA blocked the request                            |
| `RATE_LIMITED`           | `4`   | HTTP 429; the message includes YouTube's `Retry-After` when it sends one      |
| `PO_TOKEN_REQUIRED`      | `4`   | The caption URL needs a Proof of Origin token, which ReadTube does not create |
| `NETWORK_ERROR`          | `5`   | Network failure or an unexpected HTTP status                                  |
| `TIMEOUT`                | `5`   | Fetching the video took longer than `--timeout`                               |
| `ABORTED`                | `130` | Interrupted with Ctrl+C                                                       |
| `INVALID_RESPONSE`       | `6`   | Empty or malformed response                                                   |
| `API_CHANGED`            | `6`   | The response no longer has the expected structure                             |

Network errors and HTTP 5xx responses are retried up to twice with exponential backoff; HTTP 429 and the other
errors are never retried.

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

## Proxies

ReadTube sends its requests, all of them HTTPS, through the proxy in `HTTPS_PROXY` (or `https_proxy`), except for the
hosts listed in `NO_PROXY`:

```bash
HTTPS_PROXY=http://proxy.example.com:8080 readtube "URL"
```

ReadTube tunnels its HTTPS requests through the proxy with `CONNECT`; put `user:password@` in the proxy URL when it
needs a login. `HTTP_PROXY` (for plain HTTP) and `ALL_PROXY` are not used, and neither are SOCKS proxies: a `socks`
URL means no proxy. ReadTube trusts only its built-in root certificates, so a proxy that intercepts TLS with its own
certificate authority is rejected (see [Limitations](limitations.md)).
