import { parseArgs } from "node:util";
import {
	formatTranscript,
	getTranscript,
	getVideoMetadata,
	isReadTubeError,
	listTranscripts,
	type ReadTubeErrorCode,
	TRANSCRIPT_FORMATS,
	type TranscriptFormat,
	type TranscriptOptions,
	type TranscriptTrack,
	VERSION,
	type VideoMetadata,
} from "../index.js";

/** Process exit codes. */
export const EXIT = {
	OK: 0,
	ERROR: 1,
	USAGE: 2,
	NOT_FOUND: 3,
	BLOCKED: 4,
	NETWORK: 5,
	BAD_RESPONSE: 6,
	ABORTED: 130,
} as const;

const EXIT_BY_CODE: Record<ReadTubeErrorCode, number> = {
	INVALID_VIDEO_ID: EXIT.USAGE,
	VIDEO_UNAVAILABLE: EXIT.NOT_FOUND,
	TRANSCRIPTS_DISABLED: EXIT.NOT_FOUND,
	TRANSCRIPT_NOT_FOUND: EXIT.NOT_FOUND,
	LANGUAGE_NOT_AVAILABLE: EXIT.NOT_FOUND,
	TRANSLATION_NOT_AVAILABLE: EXIT.NOT_FOUND,
	AGE_RESTRICTED: EXIT.NOT_FOUND,
	CONSENT_REQUIRED: EXIT.BLOCKED,
	IP_BLOCKED: EXIT.BLOCKED,
	RATE_LIMITED: EXIT.BLOCKED,
	PO_TOKEN_REQUIRED: EXIT.BLOCKED,
	NETWORK_ERROR: EXIT.NETWORK,
	TIMEOUT: EXIT.NETWORK,
	ABORTED: EXIT.ABORTED,
	INVALID_RESPONSE: EXIT.BAD_RESPONSE,
	API_CHANGED: EXIT.BAD_RESPONSE,
};

/** Everything the CLI needs from its environment, injectable for tests. */
export interface CliIo {
	stdout: (text: string) => void | Promise<void>;
	stderr: (text: string) => void;
	/** Reads all of standard input; undefined when stdin is an interactive terminal. */
	readStdin?: () => Promise<string>;
	writeFile: (path: string, content: string) => Promise<void>;
	fetch?: typeof globalThis.fetch;
	signal?: AbortSignal;
}

export const HELP = `readtube – YouTube transcript and subtitle downloader for humans and AI agents

Usage:
  readtube <url-or-id> [options]
  echo <url-or-id> | readtube [options]

Options:
  -l, --lang <codes>       Preferred languages in order, comma-separated (e.g. cs,en)
  -f, --format <format>    text (default), markdown, json, srt or vtt
  -t, --timestamps         Add timestamps to text and markdown output
      --no-header          Markdown without the video details header
      --no-chapters        Markdown without the video's chapter headings
  -g, --generated-only     Only use automatically generated captions
      --prefer-generated   Prefer automatic captions over manual ones
      --translate <code>   Translate into a language (YouTube machine translation)
      --list               List the available caption tracks
      --metadata           Print video details instead of the transcript
  -o, --output <file>      Write to a file instead of standard output
      --timeout <seconds>  Give up after this many seconds (default: 30)
  -v, --verbose            Print diagnostics to standard error
  -h, --help               Show this help
  -V, --version            Show the version

Without --lang, the video's original language is used. Video IDs starting
with "-" can be passed after "--": readtube -- -abcdefghij

Exit codes:
  0 success                      4 blocked by YouTube (bot check, rate limit,
  1 unexpected error               PO token, consent)
  2 invalid usage or video ID    5 network error or timeout
  3 video, transcript or         6 unexpected response from YouTube
    language not available       130 interrupted

Examples:
  readtube https://youtu.be/jNQXAC9IVRw
  readtube jNQXAC9IVRw --lang cs,en --format markdown
  readtube "URL" --format json | jq '.segments | length'
  readtube "URL" --format markdown | claude -p "Summarize this video"
`;

const FORMAT_ALIASES: Record<string, TranscriptFormat> = {
	text: "text",
	txt: "text",
	markdown: "markdown",
	md: "markdown",
	json: "json",
	srt: "srt",
	vtt: "vtt",
	webvtt: "vtt",
};

const OPTIONS = {
	help: { type: "boolean", short: "h" },
	version: { type: "boolean", short: "V" },
	lang: { type: "string", short: "l", multiple: true },
	format: { type: "string", short: "f" },
	timestamps: { type: "boolean", short: "t" },
	"no-header": { type: "boolean" },
	"no-chapters": { type: "boolean" },
	"generated-only": { type: "boolean", short: "g" },
	"prefer-generated": { type: "boolean" },
	translate: { type: "string" },
	list: { type: "boolean" },
	metadata: { type: "boolean" },
	output: { type: "string", short: "o" },
	timeout: { type: "string" },
	verbose: { type: "boolean", short: "v" },
} as const;

class UsageError extends Error {}

/** Runs the CLI and resolves to the process exit code. Never throws. */
export async function run(argv: string[], io: CliIo): Promise<number> {
	let verbose = false;
	try {
		const { values, positionals } = parseArgs({
			args: moveDashIdsToPositionals(argv),
			options: OPTIONS,
			allowPositionals: true,
			strict: true,
		});
		verbose = values.verbose === true;

		if (values.help) {
			await io.stdout(HELP);
			return EXIT.OK;
		}
		if (values.version) {
			await io.stdout(`${VERSION}\n`);
			return EXIT.OK;
		}
		if (values.list && values.metadata)
			throw new UsageError("Use either --list or --metadata, not both.");
		if (positionals.length > 1) throw new UsageError("Pass a single video URL or ID.");

		const input = positionals[0] ?? (await readInput(io));
		const format = resolveFormat(values.format, values.output);
		const timeout = parseTimeout(values.timeout);
		const debug = verbose ? (message: string) => io.stderr(`readtube: ${message}\n`) : undefined;

		const request = {
			...(timeout === undefined ? {} : { timeout }),
			...(io.signal === undefined ? {} : { signal: io.signal }),
			...(io.fetch === undefined && debug === undefined
				? {}
				: { fetch: debug ? loggingFetch(io.fetch ?? globalThis.fetch, debug) : io.fetch }),
		};

		let output: string;
		if (values.list) {
			const tracks = await listTranscripts(input, request);
			output = format === "json" ? JSON.stringify(tracks, null, 2) : formatTracks(tracks);
		} else if (values.metadata) {
			const metadata = await getVideoMetadata(input, request);
			output = formatMetadata(metadata, format);
		} else {
			const languages = (values.lang ?? [])
				.flatMap((value) => value.split(","))
				.map((code) => code.trim())
				.filter(Boolean);
			const options: TranscriptOptions = {
				...request,
				...(languages.length > 0 ? { languages } : {}),
				...(values["generated-only"] ? { generatedOnly: true } : {}),
				...(values["prefer-generated"] ? { preferGenerated: true } : {}),
				...(values.translate ? { translateTo: values.translate } : {}),
			};
			const started = Date.now();
			const transcript = await getTranscript(input, options);
			debug?.(
				`selected ${transcript.languageCode} (${transcript.isGenerated ? "auto-generated" : "manual"}` +
					`${transcript.isTranslated ? `, translated from ${transcript.translatedFrom}` : ""}), ` +
					`${transcript.segments.length} segments in ${Date.now() - started} ms`,
			);
			output = formatTranscript(transcript, format, {
				timestamps: values.timestamps === true,
				metadata: values["no-header"] !== true,
				chapters: values["no-chapters"] !== true,
			});
		}

		const content = output.endsWith("\n") || output === "" ? output : `${output}\n`;
		if (values.output !== undefined) {
			await io.writeFile(values.output, content);
			debug?.(`wrote ${values.output}`);
		} else {
			await io.stdout(content);
		}
		return EXIT.OK;
	} catch (error) {
		return report(error, io, verbose);
	}
}

function report(error: unknown, io: CliIo, verbose: boolean): number {
	if (isReadTubeError(error)) {
		io.stderr(`readtube: ${error.message} [${error.code}]\n`);
		if (verbose && error.cause !== undefined)
			io.stderr(`readtube: cause: ${describe(error.cause)}\n`);
		return EXIT_BY_CODE[error.code] ?? EXIT.ERROR;
	}
	if (error instanceof UsageError || isParseArgsError(error)) {
		io.stderr(`readtube: ${(error as Error).message}\nRun "readtube --help" for usage.\n`);
		return EXIT.USAGE;
	}
	io.stderr(`readtube: unexpected error: ${describe(error)}\n`);
	if (verbose && error instanceof Error && error.stack) io.stderr(`${error.stack}\n`);
	return EXIT.ERROR;
}

async function readInput(io: CliIo): Promise<string> {
	const text = io.readStdin ? await io.readStdin() : "";
	const line = text
		.split(/\r?\n/)
		.map((value) => value.trim())
		.find(Boolean);
	if (line === undefined) throw new UsageError("No video URL or ID given.");
	return line;
}

function resolveFormat(value: string | undefined, output: string | undefined): TranscriptFormat {
	if (value !== undefined) {
		const format = FORMAT_ALIASES[value.toLowerCase()];
		if (format === undefined) {
			throw new UsageError(
				`Unknown format "${value}". Use one of: ${TRANSCRIPT_FORMATS.join(", ")}.`,
			);
		}
		return format;
	}
	const extension = output?.match(/\.([a-z0-9]+)$/i)?.[1]?.toLowerCase();
	return (extension !== undefined ? FORMAT_ALIASES[extension] : undefined) ?? "text";
}

function parseTimeout(value: string | undefined): number | undefined {
	if (value === undefined) return undefined;
	const seconds = Number(value);
	if (!Number.isFinite(seconds) || seconds <= 0) {
		throw new UsageError(`Invalid --timeout "${value}". Give a number of seconds.`);
	}
	return Math.round(seconds * 1000);
}

/**
 * Video IDs may start with "-", which would be read as an option. Tokens that look like
 * such an ID are passed as positionals.
 */
function moveDashIdsToPositionals(argv: string[]): string[] {
	const separator = argv.indexOf("--");
	const head = separator === -1 ? argv : argv.slice(0, separator);
	const tail = separator === -1 ? [] : argv.slice(separator + 1);
	const isDashId = (token: string) => /^-[A-Za-z0-9_][A-Za-z0-9_-]{9}$/.test(token);
	const ids = head.filter(isDashId);
	if (ids.length === 0) return argv;
	return [...head.filter((token) => !isDashId(token)), "--", ...ids, ...tail];
}

function formatTracks(tracks: TranscriptTrack[]): string {
	if (tracks.length === 0) return "No captions available.";
	const codeWidth = Math.max(...tracks.map((track) => track.languageCode.length));
	const nameWidth = Math.max(...tracks.map((track) => track.language.length));
	return tracks
		.map((track) =>
			[
				track.languageCode.padEnd(codeWidth),
				track.language.padEnd(nameWidth),
				(track.isGenerated ? "auto-generated" : "manual").padEnd(14),
				track.isTranslatable ? "translatable" : "",
			]
				.join("  ")
				.trimEnd(),
		)
		.join("\n");
}

function formatMetadata(metadata: VideoMetadata, format: TranscriptFormat): string {
	if (format === "json") return JSON.stringify(metadata, null, 2);
	const duration = metadata.duration === undefined ? undefined : clock(metadata.duration);
	if (format === "markdown") {
		const lines = [`# ${metadata.title ?? metadata.id}`, "", `- Source: ${metadata.url}`];
		if (metadata.author !== undefined) lines.push(`- Author: ${metadata.author}`);
		if (metadata.channelId !== undefined) lines.push(`- Channel ID: ${metadata.channelId}`);
		if (duration !== undefined) lines.push(`- Duration: ${duration}`);
		if (metadata.thumbnail !== undefined) lines.push(`- Thumbnail: ${metadata.thumbnail}`);
		if (metadata.chapters !== undefined) {
			lines.push("", "## Chapters", "");
			for (const chapter of metadata.chapters) {
				lines.push(
					`- [${clock(chapter.start)}](${metadata.url}&t=${chapter.start}s) ${chapter.title}`,
				);
			}
		}
		if (metadata.description !== undefined)
			lines.push("", "## Description", "", metadata.description);
		return lines.join("\n");
	}
	const fields: [string, string | undefined][] = [
		["ID", metadata.id],
		["URL", metadata.url],
		["Title", metadata.title],
		["Author", metadata.author],
		["Channel ID", metadata.channelId],
		["Duration", duration],
		["Thumbnail", metadata.thumbnail],
	];
	const lines = fields
		.filter(([, value]) => value !== undefined)
		.map(([name, value]) => `${name}: ${value}`);
	if (metadata.chapters !== undefined) {
		lines.push("", "Chapters:");
		for (const chapter of metadata.chapters) lines.push(`${clock(chapter.start)} ${chapter.title}`);
	}
	if (metadata.description !== undefined) lines.push("", metadata.description);
	return lines.join("\n");
}

function clock(seconds: number): string {
	const h = Math.floor(seconds / 3600);
	const m = Math.floor((seconds % 3600) / 60);
	const s = Math.floor(seconds % 60);
	const mm = h > 0 ? String(m).padStart(2, "0") : String(m);
	return `${h > 0 ? `${h}:` : ""}${mm}:${String(s).padStart(2, "0")}`;
}

/** Wraps fetch to log each request (without query parameters) in verbose mode. */
function loggingFetch(
	fetchImpl: typeof globalThis.fetch,
	log: (message: string) => void,
): typeof globalThis.fetch {
	return (async (input: RequestInfo | URL, init?: RequestInit) => {
		const url = new URL(input instanceof Request ? input.url : String(input));
		const label = `${init?.method ?? "GET"} ${url.origin}${url.pathname}`;
		const started = Date.now();
		try {
			const response = await fetchImpl(input, init);
			log(`${label} → ${response.status} (${Date.now() - started} ms)`);
			return response;
		} catch (error) {
			log(`${label} → failed: ${describe(error)}`);
			throw error;
		}
	}) as typeof globalThis.fetch;
}

function isParseArgsError(error: unknown): boolean {
	const code =
		error instanceof TypeError ? (error as TypeError & { code?: unknown }).code : undefined;
	return typeof code === "string" && code.startsWith("ERR_PARSE_ARGS");
}

function describe(error: unknown): string {
	return error instanceof Error ? error.message : String(error);
}
