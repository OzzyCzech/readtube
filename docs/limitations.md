# Limitations and compatibility

[ReadTube](../README.md) › Limitations

## Known limitations

- **Unofficial API.** ReadTube follows what YouTube's Android app does. When YouTube changes it, expect `API_CHANGED`,
  `PO_TOKEN_REQUIRED` or `INVALID_RESPONSE` until ReadTube is updated. YouTube-specific settings live in
  [`src/youtube/config.rs`](../src/youtube/config.rs).
- **IP blocking.** YouTube often blocks cloud and datacenter IPs (`IP_BLOCKED`, `RATE_LIMITED`). ReadTube does not
  bypass CAPTCHAs or bot checks and does not rotate IPs. A proxy you are allowed to use can help: ReadTube honors
  `HTTPS_PROXY` ([CLI › Proxies](cli.md#proxies)).
- **Built-in root certificates.** ReadTube verifies YouTube's certificate against the Mozilla root certificates built
  into the binary, not against the system's certificate store. A proxy or security product that intercepts TLS with
  its own certificate authority is therefore not trusted, and the requests fail with `NETWORK_ERROR`.
- **No translation.** As of December 2026, YouTube answers anonymous requests for auto-translated captions with
  HTTP 429, while the original captions download fine (also reported upstream in
  [youtube-transcript-api#572](https://github.com/jdepoix/youtube-transcript-api/issues/572)). ReadTube therefore
  does not translate: it returns only languages the video has captions in. Fetch the original and translate it
  yourself.
- **No sign-in.** Age-restricted, private and members-only videos are not supported.
- **Live streams.** Captions of a stream that is still live are usually not available until it ends.
- **No speech recognition.** Videos without captions have no transcript.

## Platforms

| Platform    | Binary                                                                           |
| ----------- | -------------------------------------------------------------------------------- |
| macOS arm64 | ✅ Homebrew and release archive                                                  |
| macOS x64   | ✅ Homebrew and release archive                                                  |
| Linux arm64 | ✅ Homebrew and release archive; static (musl), runs on any distribution         |
| Linux x64   | ✅ Homebrew and release archive; static (musl), runs on any distribution         |
| Windows x64 | ✅ Release archive (`.zip`); the C runtime is linked in, nothing else to install |

Each release archive holds a single `readtube` binary of about 2 MB; it needs no runtime. On other platforms that
Rust supports, `cargo install --git https://github.com/OzzyCzech/readtube --locked` may work, but it is not tested.

## What has been verified against live YouTube

Verified on 2026-12-21 on macOS with the native (Rust) build: the live tests
(`READTUBE_LIVE=1 cargo test --test live`); byte-identical output, errors and exit codes to ReadTube 0.6.0 for text,
Markdown, JSON, SRT, WebVTT, `--list`, `--metadata`, `--output` to a file and to a directory, input on stdin and an
unavailable language; cache entries that each version reads from the other; fetching through an HTTP proxy, timeouts,
Ctrl+C and pipes closing early.

Verified on 2026-12-07 with ReadTube 0.4.0 (TypeScript), whose behavior the native build reproduces:

- Manual captions in the original language, automatic captions, explicit languages and regional fallback (`de` →
  `de-DE`), auto-dubbed videos, track listing, metadata, text and Markdown output, several videos in one call and the
  cache.
- Machine translation: refused with HTTP 429.

Verified on 2026-12-04 with the TypeScript version: Czech videos with automatic captions only, JSON/SRT/WebVTT output,
stdin input, pipes closing early, timeout and Ctrl+C handling.

Every `cargo test` replays 244 CLI scenarios recorded from ReadTube 0.6.0 against a simulated YouTube and requires
the same exit code, output, files and requests. Tested with fixtures only: cookie consent pages, CAPTCHA pages, bot
checks, age restrictions, unavailable videos, PO-token caption URLs, rate limiting, retries and XML caption formats.
The fixtures are sanitized excerpts of real responses or follow the structures documented by the reference
implementation.
