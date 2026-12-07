# Limitations and compatibility

[ReadTube](../README.md) › Limitations

## Known limitations

- **Unofficial API.** ReadTube follows what YouTube's Android app does. When YouTube changes it, expect `API_CHANGED`,
  `PO_TOKEN_REQUIRED` or `INVALID_RESPONSE` until ReadTube is updated. YouTube-specific settings live in
  [`src/youtube/config.ts`](../src/youtube/config.ts).
- **IP blocking.** YouTube often blocks cloud and datacenter IPs (`IP_BLOCKED`, `RATE_LIMITED`). ReadTube does not
  bypass CAPTCHAs or bot checks and does not rotate IPs. A proxy you are allowed to use can help: the CLI honors
  `HTTPS_PROXY` ([CLI › Proxies](cli.md#proxies)), and the library takes a custom `fetch`.
- **Machine translation is currently refused.** As of December 2026, YouTube answers anonymous requests for
  auto-translated captions with HTTP 429, while the original captions download fine (also reported upstream in
  [youtube-transcript-api#572](https://github.com/jdepoix/youtube-transcript-api/issues/572)). ReadTube reports this as
  `TRANSLATION_NOT_AVAILABLE`. The list of languages YouTube offers for translation is also short (about 18).
- **No sign-in.** Age-restricted, private and members-only videos are not supported.
- **Live streams.** Captions of a stream that is still live are usually not available until it ends.
- **No speech recognition.** Videos without captions have no transcript.

## Runtime compatibility

| Runtime         | Support                                                                                          |
| --------------- | ------------------------------------------------------------------------------------------------ |
| Node.js ≥ 22    | ✅ Library and CLI                                                                               |
| Bun             | ✅ Library and CLI, plus standalone executables via `bun build --compile`                        |
| Deno 2          | ✅ Library                                                                                       |
| Edge/serverless | Should work wherever `fetch`, `AbortSignal.timeout` and `AbortSignal.any` exist (not tested)     |
| Browsers        | ❌ YouTube does not send CORS headers, so browsers block the requests. Run ReadTube on a server. |

The core library uses only web-standard APIs. Runtime-specific code (arguments, streams, files, signals, the cache)
lives in the CLI.

## What has been verified against live YouTube

Verified on 2026-12-07 from a residential connection, using ReadTube 0.4.0 itself (the Bun live tests, the built CLI
on Node.js and the published package through npx):

- Manual captions in the original language, automatic captions, explicit languages and regional fallback (`de` →
  `de-DE`), auto-dubbed videos, track listing, metadata, text and Markdown output, several videos in one call and the
  cache.
- Machine translation: refused with HTTP 429 and reported as `TRANSLATION_NOT_AVAILABLE`.

Last verified on 2026-12-04: Czech videos with automatic captions only, JSON/SRT/WebVTT output, stdin input, pipes
closing early, timeout and Ctrl+C handling.

Tested with fixtures only: cookie consent pages, CAPTCHA pages, bot checks, age restrictions, unavailable videos,
PO-token caption URLs, rate limiting, retries, XML caption formats and successful machine translation. The fixtures are
sanitized excerpts of real responses or follow the structures documented by the reference implementation.
