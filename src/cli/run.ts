import { parseArgs } from "node:util";
import {
	type FormatOptions,
	formatTranscript,
	getTranscript,
	getVideoMetadata,
	isReadTubeError,
	listTranscripts,
	parseVideoId,
	type ReadTubeErrorCode,
	type RequestOptions,
	type Transcript,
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
	/** Whether the path is an existing directory; false when it cannot be checked. */
	isDirectory?: (path: string) => Promise<boolean>;
	/** Creates the directory and its parents; does nothing when it exists. */
	makeDirectory?: (path: string) => Promise<void>;
	fetch?: typeof globalThis.fetch;
	signal?: AbortSignal;
	/** Results from YouTube kept between runs; without it, nothing is cached. */
	cache?: Cache;
}

/** Stores strings by key. Any error it throws is treated as a cache miss. */
export interface Cache {
	/** The value stored under the key, or undefined when there is none or it has expired. */
	get: (key: string) => Promise<string | undefined>;
	set: (key: string, value: string) => Promise<void>;
}

export const HELP = `readtube – YouTube transcript and subtitle downloader for humans and AI agents

Usage:
  readtube <url-or-id>... [options]
  echo <url-or-id> | readtube [options]

Output (plain text by default):
      --md, --markdown     Markdown with the title, video details and chapters
      --json               Complete structured data
      --srt, --vtt         Subtitles (one video per file)
  -t, --timestamps         Add timestamps to text and Markdown
  -o, --output <path>      Write to a file; .md, .json, .srt and .vtt pick the format
                           A directory (or a path ending in /) gets one file per
                           video, named after its title

Captions:
  -l, --lang <codes>       Preferred languages in order, comma-separated (e.g. cs,en)
  -g, --generated-only     Only use automatically generated captions

Instead of the transcript:
      --list               List the available caption tracks
      --metadata           Print the video details

Other:
      --timeout <seconds>  Give up after this many seconds (default: 30)
      --no-cache           Fetch from YouTube again instead of using a cached result
  -v, --verbose            Print diagnostics to standard error
  -h, --help               Show this help
  -V, --version            Show the version

Without --lang, the video's original language is used. Video IDs starting
with "-" can be passed after "--": readtube -- -abcdefghij

Several videos: pass several URLs or IDs, or one per line on standard input.
They are fetched one after another; text output puts "==> title (URL) <=="
before each video, Markdown separates them with "---", and JSON is an array.

Results are cached for 3 days in the user cache directory. READTUBE_CACHE_DIR
moves the cache, READTUBE_NO_CACHE=1 turns it off.

Exit codes:
  0 success                      4 blocked by YouTube (bot check, rate limit,
  1 unexpected error               PO token, consent)
  2 invalid usage or video ID    5 network error or timeout
  3 video, transcript or         6 unexpected response from YouTube
    language not available       130 interrupted
With several videos, the exit code is that of the first failed video, and the
others are still printed. A block (4) or an interrupt stops the remaining ones.

Examples:
  readtube https://youtu.be/jNQXAC9IVRw
  readtube jNQXAC9IVRw --lang cs,en --md
  readtube "URL" --json | jq '.segments | length'
  readtube "URL" --md | claude -p "Summarize this video"
  readtube "URL" -o subtitles.srt
  readtube "URL1" "URL2" --md -o ~/Downloads/
  readtube "URL1" "URL2" --md > videos.md
`;

/** The output format options and the format each one selects. */
const FORMAT_FLAGS = {
	md: "markdown",
	markdown: "markdown",
	json: "json",
	srt: "srt",
	vtt: "vtt",
} as const satisfies Record<string, TranscriptFormat>;

type FormatFlag = keyof typeof FORMAT_FLAGS;

const FORMAT_BY_EXTENSION = new Map<string, TranscriptFormat>([
	["txt", "text"],
	["text", "text"],
	["md", "markdown"],
	["markdown", "markdown"],
	["json", "json"],
	["srt", "srt"],
	["vtt", "vtt"],
	["webvtt", "vtt"],
]);

/** Options that earlier versions had, with what to do instead. */
const REMOVED_OPTIONS = new Map([
	["--format", "use --md, --json, --srt or --vtt"],
	["-f", "use --md, --json, --srt or --vtt"],
	["--no-header", "Markdown always has the video details, plain text has none"],
	["--no-chapters", "Markdown always has the chapter headings, plain text has none"],
	["--prefer-generated", "use -g, --generated-only for automatic captions"],
	["--translate", "YouTube refuses machine translations"],
]);

const OPTIONS = {
	help: { type: "boolean", short: "h" },
	version: { type: "boolean", short: "V" },
	lang: { type: "string", short: "l", multiple: true },
	md: { type: "boolean" },
	markdown: { type: "boolean" },
	json: { type: "boolean" },
	srt: { type: "boolean" },
	vtt: { type: "boolean" },
	timestamps: { type: "boolean", short: "t" },
	"generated-only": { type: "boolean", short: "g" },
	list: { type: "boolean" },
	metadata: { type: "boolean" },
	output: { type: "string", short: "o" },
	timeout: { type: "string" },
	"no-cache": { type: "boolean" },
	verbose: { type: "boolean", short: "v" },
} as const;

type Mode = "transcript" | "list" | "metadata";

/** What one video produced, by mode. */
type Result =
	| { mode: "transcript"; id: string; value: Transcript }
	| { mode: "list"; id: string; value: TranscriptTrack[] }
	| { mode: "metadata"; id: string; value: VideoMetadata };

class UsageError extends Error {}

/** Runs the CLI and resolves to the process exit code. Never throws. */
export async function run(argv: string[], io: CliIo): Promise<number> {
	let verbose = false;
	try {
		rejectRemovedOptions(argv);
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

		const inputs = positionals.length > 0 ? positionals : await readInputs(io);
		const directory = await outputDirectory(values.output, io);
		const format = resolveFormat(values, directory === undefined ? values.output : undefined);
		const timeout = parseTimeout(values.timeout);
		const mode: Mode = values.list ? "list" : values.metadata ? "metadata" : "transcript";
		// Their files would take the names of the transcripts and replace them.
		if (directory !== undefined && mode !== "transcript") {
			throw new UsageError(`--${mode} takes a file for --output, not a directory.`);
		}
		const ids = [...new Set(inputs.map((input) => parseVideoId(input)))];
		const single = ids.length === 1;
		const subtitles = format === "srt" || format === "vtt";
		if (!single && mode === "transcript" && subtitles && directory === undefined) {
			throw new UsageError(`--${format} takes one video at a time, or give --output a directory.`);
		}
		const debug = verbose ? (message: string) => io.stderr(`readtube: ${message}\n`) : undefined;

		const request: RequestOptions = {
			...(timeout === undefined ? {} : { timeout }),
			...(io.signal === undefined ? {} : { signal: io.signal }),
			...(io.fetch === undefined && debug === undefined
				? {}
				: { fetch: debug ? loggingFetch(io.fetch ?? globalThis.fetch, debug) : io.fetch }),
		};
		const languages = (values.lang ?? [])
			.flatMap((value) => value.split(","))
			.map((code) => code.trim())
			.filter(Boolean);
		const selection: TranscriptOptions = {
			...(languages.length > 0 ? { languages } : {}),
			...(values["generated-only"] ? { generatedOnly: true } : {}),
		};
		const cache =
			io.cache === undefined ? undefined : { store: io.cache, read: !values["no-cache"] };

		const load = async (id: string): Promise<Result> => {
			const label = single ? "" : `${id}: `;
			if (mode === "list") {
				const value = await cached(cache, debug, label, { mode, id }, Array.isArray, () =>
					listTranscripts(id, request),
				);
				return { mode, id, value };
			}
			if (mode === "metadata") {
				const value = await cached(cache, debug, label, { mode, id }, isVideo, () =>
					getVideoMetadata(id, request),
				);
				return { mode, id, value };
			}
			const started = Date.now();
			const value = await cached(
				cache,
				debug,
				label,
				{ mode, id, ...selection },
				isTranscript,
				() => getTranscript(id, { ...request, ...selection }),
			);
			debug?.(
				`${label}selected ${value.languageCode} (${value.isGenerated ? "auto-generated" : "manual"}), ` +
					`${value.segments.length} segments in ${Date.now() - started} ms`,
			);
			return { mode, id, value };
		};

		const results: Result[] = [];
		let exitCode: number = EXIT.OK;
		for (const [index, id] of ids.entries()) {
			try {
				results.push(await load(id));
			} catch (error) {
				// One video keeps the plain error message; with several, each failure names its video.
				if (single) throw error;
				const code = report(error, io, verbose, id);
				if (exitCode === EXIT.OK) exitCode = code;
				const remaining = ids.length - index - 1;
				if ((code === EXIT.BLOCKED || code === EXIT.ABORTED) && remaining > 0) {
					io.stderr(
						`readtube: stopped; ${remaining} more ${remaining === 1 ? "video was" : "videos were"} not requested.\n`,
					);
					break;
				}
			}
		}
		if (results.length === 0) return exitCode;

		const options: FormatOptions = { timestamps: values.timestamps === true };
		if (directory !== undefined) {
			await io.makeDirectory?.(directory);
			const used = new Set<string>();
			for (const result of results) {
				const path = joinPath(
					directory,
					uniqueName(fileName(videoOf(result)?.title, result.id), format, used),
				);
				await io.writeFile(path, withNewline(render([result], format, true, options)));
				debug?.(`wrote ${path}`);
				await io.stdout(`${path}\n`);
			}
			return exitCode;
		}
		const content = withNewline(render(results, format, single, options));
		if (values.output !== undefined) {
			await io.writeFile(values.output, content);
			debug?.(`wrote ${values.output}`);
		} else {
			await io.stdout(content);
		}
		return exitCode;
	} catch (error) {
		return report(error, io, verbose);
	}
}

/**
 * Returns the cached result for the key, or fetches it and caches it. The key includes the
 * version, because the shape of a result may change between releases. Cache errors are misses.
 */
async function cached<T>(
	cache: { store: Cache; read: boolean } | undefined,
	debug: ((message: string) => void) | undefined,
	label: string,
	request: Record<string, unknown>,
	isValid: (value: unknown) => boolean,
	fetchValue: () => Promise<T>,
): Promise<T> {
	const key = JSON.stringify({ version: VERSION, ...request });
	if (cache?.read) {
		try {
			const hit = await cache.store.get(key);
			if (hit !== undefined) {
				const value: unknown = JSON.parse(hit);
				if (!isValid(value)) throw new Error("unexpected entry");
				debug?.(`${label}from the cache`);
				return value as T;
			}
		} catch (error) {
			debug?.(`${label}cache read failed: ${describe(error)}`);
		}
	}
	const value = await fetchValue();
	if (cache !== undefined) {
		try {
			await cache.store.set(key, JSON.stringify(value));
		} catch (error) {
			debug?.(`${label}cache write failed: ${describe(error)}`);
		}
	}
	return value;
}

function isVideo(value: unknown): boolean {
	return (
		typeof value === "object" && value !== null && typeof (value as VideoMetadata).id === "string"
	);
}

function isTranscript(value: unknown): boolean {
	const transcript = value as Transcript | null;
	return (
		typeof transcript === "object" &&
		transcript !== null &&
		isVideo(transcript.video) &&
		Array.isArray(transcript.segments)
	);
}

/** One video's output as before; several are separated, and JSON becomes an array. */
function render(
	results: Result[],
	format: TranscriptFormat,
	single: boolean,
	options: FormatOptions,
): string {
	if (format === "json") {
		const values = results.map((result) => result.value);
		return JSON.stringify(single ? values[0] : values, null, 2);
	}
	const blocks = results.map((result) => {
		switch (result.mode) {
			case "list":
				return formatTracks(result.value);
			case "metadata":
				return formatMetadata(result.value, format);
			default:
				return formatTranscript(result.value, format, options);
		}
	});
	if (single) return blocks[0] ?? "";
	if (format === "markdown") return blocks.map((block) => block.trimEnd()).join("\n\n---\n\n");
	return results
		.map((result, index) => `==> ${heading(result)} <==\n${(blocks[index] ?? "").trimEnd()}`)
		.join("\n\n");
}

function withNewline(output: string): string {
	return output.endsWith("\n") || output === "" ? output : `${output}\n`;
}

/** The video details of a result; track lists have none. */
function videoOf(result: Result): VideoMetadata | undefined {
	if (result.mode === "transcript") return result.value.video;
	return result.mode === "metadata" ? result.value : undefined;
}

function heading(result: Result): string {
	const video = videoOf(result);
	const url = video?.url ?? `https://www.youtube.com/watch?v=${result.id}`;
	return video?.title === undefined ? url : `${video.title} (${url})`;
}

function report(error: unknown, io: CliIo, verbose: boolean, videoId?: string): number {
	if (isReadTubeError(error)) {
		io.stderr(`readtube: ${videoId ? `${videoId}: ` : ""}${error.message} [${error.code}]\n`);
		if (verbose && error.cause !== undefined)
			io.stderr(`readtube: cause: ${describe(error.cause)}\n`);
		return EXIT_BY_CODE[error.code] ?? EXIT.ERROR;
	}
	if (error instanceof UsageError || isParseArgsError(error)) {
		io.stderr(`readtube: ${(error as Error).message}\nRun "readtube --help" for usage.\n`);
		return EXIT.USAGE;
	}
	io.stderr(`readtube: ${videoId ? `${videoId}: ` : ""}unexpected error: ${describe(error)}\n`);
	if (verbose && error instanceof Error && error.stack) io.stderr(`${error.stack}\n`);
	return EXIT.ERROR;
}

/** Every non-empty line of standard input is a video. */
async function readInputs(io: CliIo): Promise<string[]> {
	const text = io.readStdin ? await io.readStdin() : "";
	const lines = text
		.split(/\r?\n/)
		.map((value) => value.trim())
		.filter(Boolean);
	if (lines.length === 0) throw new UsageError("No video URL or ID given.");
	return lines;
}

/**
 * The directory --output names: a path ending in a slash (created when missing) or an existing
 * directory. Anything else, also when it cannot be checked, is a file.
 */
async function outputDirectory(output: string | undefined, io: CliIo): Promise<string | undefined> {
	if (output === undefined || output === "") return undefined;
	if (/[\\/]$/.test(output)) return output;
	try {
		return (await io.isDirectory?.(output)) ? output : undefined;
	} catch {
		return undefined;
	}
}

const EXTENSION_BY_FORMAT: Record<TranscriptFormat, string> = {
	text: "txt",
	markdown: "md",
	json: "json",
	srt: "srt",
	vtt: "vtt",
};

/** Room for " (2)" and the extension within the 255 bytes most file systems allow. */
const MAX_NAME_BYTES = 200;

/** Names Windows reserves for devices, also with an extension. */
const RESERVED_NAME = /^(con|prn|aux|nul|com[0-9¹²³]|lpt[0-9¹²³])(\..*)?$/i;

/**
 * A file name (without extension) from a video title that is safe on every platform: no path
 * separators or characters Windows and macOS refuse, no control or bidirectional characters, no
 * leading dots (hidden files, "..") and no trailing dots or spaces. Falls back to the video ID
 * when the video has no title or nothing usable is left of it.
 */
export function fileName(title: string | undefined, id: string): string {
	const cleaned = (title ?? "")
		.normalize("NFC")
		.replace(/[\p{Cc}\u200e\u200f\u202a-\u202e\u2066-\u2069/\\:*?"<>|]+/gu, " ")
		.replace(/\s+/g, " ")
		.replace(/^[\s.]+/, "");
	const name = truncateBytes(cleaned, MAX_NAME_BYTES).replace(/[\s.]+$/, "");
	return name === "" || RESERVED_NAME.test(name) ? id : name;
}

/** The text cut to at most this many UTF-8 bytes, never inside a character. */
function truncateBytes(text: string, maxBytes: number): string {
	const encoder = new TextEncoder();
	if (encoder.encode(text).length <= maxBytes) return text;
	let result = "";
	let bytes = 0;
	for (const character of text) {
		bytes += encoder.encode(character).length;
		if (bytes > maxBytes) break;
		result += character;
	}
	return result;
}

/**
 * The name with the format's extension and, when an earlier video of this run took it, a number:
 * "Title (2).md". Names are compared ignoring case, as macOS and Windows do.
 */
function uniqueName(name: string, format: TranscriptFormat, used: Set<string>): string {
	const extension = EXTENSION_BY_FORMAT[format];
	for (let number = 1; ; number++) {
		const candidate = `${name}${number === 1 ? "" : ` (${number})`}.${extension}`;
		const key = candidate.toLowerCase();
		if (!used.has(key)) {
			used.add(key);
			return candidate;
		}
	}
}

function joinPath(directory: string, name: string): string {
	return /[\\/]$/.test(directory) ? `${directory}${name}` : `${directory}/${name}`;
}

/** A format option wins over the extension of --output; plain text is the default. */
function resolveFormat(
	flags: Partial<Record<FormatFlag, boolean | undefined>>,
	output: string | undefined,
): TranscriptFormat {
	const chosen = new Set(
		(Object.keys(FORMAT_FLAGS) as FormatFlag[])
			.filter((flag) => flags[flag] === true)
			.map((flag) => FORMAT_FLAGS[flag]),
	);
	if (chosen.size > 1) throw new UsageError("Use only one of --md, --json, --srt and --vtt.");
	const [format] = chosen;
	if (format !== undefined) return format;
	const extension = output?.match(/\.([a-z0-9]+)$/i)?.[1]?.toLowerCase();
	return (extension !== undefined ? FORMAT_BY_EXTENSION.get(extension) : undefined) ?? "text";
}

/** Options of earlier versions fail with a hint instead of a bare "Unknown option". */
function rejectRemovedOptions(argv: string[]): void {
	for (const token of argv) {
		if (token === "--") return;
		const name = token.split("=")[0] ?? token;
		const hint = REMOVED_OPTIONS.get(name);
		if (hint !== undefined) throw new UsageError(`${name} was removed: ${hint}.`);
	}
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
				track.isGenerated ? "auto-generated" : "manual",
			].join("  "),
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
