# Library

[ReadTube](../README.md) › Library

```bash
npm install readtube   # or: yarn add readtube, pnpm add readtube, bun add readtube
```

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

## Functions

| Function                                          | Returns                      | Requests |
| ------------------------------------------------- | ---------------------------- | -------- |
| `getTranscript(input, options?)`                  | `Promise<Transcript>`        | 3        |
| `getText(input, options?)`                        | `Promise<string>`            | 3        |
| `listTranscripts(input, options?)`                | `Promise<TranscriptTrack[]>` | 2        |
| `getVideoMetadata(input, options?)`               | `Promise<VideoMetadata>`     | 2        |
| `formatTranscript(transcript, format?, options?)` | `string`                     | 0        |
| `parseVideoId(input)`                             | `string`                     | 0        |

`input` is a YouTube URL (watch, `youtu.be`, Shorts, embed, live, with or without extra parameters) or a video ID.
Each operation fetches the video information once and reuses it. The library does not cache; the CLI does.

## Options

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
`timestamps`. How the language options pick a track and what each format looks like: [Transcripts](transcripts.md).

## Data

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
	chapters?: Chapter[]; // from the description, see Transcripts › Chapters
}

interface Chapter {
	title: string;
	start: number; // seconds from the start of the video
}
```

Fields YouTube does not report are left out, never guessed.

## Errors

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
