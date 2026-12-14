import { describe, expect, test } from "bun:test";
import { fileURLToPath } from "node:url";
import { type Cache, type CliIo, EXIT, fileName, HELP, run } from "../../src/cli/run.js";
import { VERSION } from "../../src/index.js";
import { fixture, status, youtube } from "../helpers.js";

interface Captured {
	code: number;
	stdout: string;
	stderr: string;
	files: Record<string, string>;
}

async function cli(argv: string[], io: Partial<CliIo> = {}): Promise<Captured> {
	let stdout = "";
	let stderr = "";
	const files: Record<string, string> = {};
	const code = await run(argv, {
		stdout: (text) => {
			stdout += text;
		},
		stderr: (text) => {
			stderr += text;
		},
		writeFile: async (path, content) => {
			files[path] = content;
		},
		fetch: youtube().fetch,
		...io,
	});
	return { code, stdout, stderr, files };
}

const multi = () => youtube({ player: fixture("player-multi.json") }).fetch;

describe("cli", () => {
	test("prints plain text to stdout by default", async () => {
		const result = await cli(["https://youtu.be/jNQXAC9IVRw"]);
		expect(result.code).toBe(EXIT.OK);
		expect(result.stdout).toStartWith("All right, so here we are, in front of the elephants");
		expect(result.stdout).toEndWith("all there is to say\n");
		expect(result.stderr).toBe("");
	});

	test("--help and --version", async () => {
		expect(await cli(["--help"])).toMatchObject({ code: 0, stdout: HELP, stderr: "" });
		expect(await cli(["-h"])).toMatchObject({ code: 0, stdout: HELP });
		expect(await cli(["--version"])).toMatchObject({ code: 0, stdout: `${VERSION}\n`, stderr: "" });
		expect(await cli(["-V"])).toMatchObject({ code: 0, stdout: `${VERSION}\n` });
	});

	test("--json writes nothing but JSON", async () => {
		const result = await cli(["jNQXAC9IVRw", "--json"]);
		const data = JSON.parse(result.stdout);
		expect(data.video.title).toBe("Me at the zoo");
		expect(data.segments).toHaveLength(6);
	});

	test.each([
		[["--md"], "# Me at the zoo\n"],
		[["--markdown"], "# Me at the zoo\n"],
		[["--md", "--markdown"], "# Me at the zoo\n"],
		[["--srt"], "1\n00:00:01,200 --> 00:00:03,360\n"],
		[["--vtt"], "WEBVTT\n\n00:00:01.200"],
	])("%p", async (flags, start) => {
		const result = await cli(["jNQXAC9IVRw", ...flags]);
		expect(result.code).toBe(0);
		expect(result.stdout).toStartWith(start);
	});

	test("--timestamps in text and Markdown", async () => {
		expect((await cli(["jNQXAC9IVRw", "-t"])).stdout).toStartWith("[00:01] All right");
		const markdown = await cli(["jNQXAC9IVRw", "--md", "--timestamps"]);
		expect(markdown.stdout).toStartWith("# Me at the zoo\n");
		expect(markdown.stdout).toContain(
			"\n- [00:01](https://www.youtube.com/watch?v=jNQXAC9IVRw&t=1s) All right",
		);
	});

	test("--lang accepts comma-separated and repeated values", async () => {
		const { fetch, calls } = youtube({ player: fixture("player-multi.json") });
		await cli(["dQw4w9WgXcQ", "--lang", "cs, ja", "--json"], { fetch });
		expect(calls[2]?.url.searchParams.get("lang")).toBe("ja");
		await cli(["dQw4w9WgXcQ", "-l", "cs", "-l", "de"], { fetch });
		expect(calls[5]?.url.searchParams.get("lang")).toBe("de-DE");
	});

	test("--generated-only", async () => {
		const { fetch, calls } = youtube({ player: fixture("player-multi.json") });
		await cli(["dQw4w9WgXcQ", "--generated-only"], { fetch });
		expect(calls[2]?.url.searchParams.get("caps")).toBe("asr");
		await cli(["dQw4w9WgXcQ", "-g"], { fetch });
		expect(calls[5]?.url.searchParams.get("caps")).toBe("asr");
	});

	test("--list as a table and as JSON", async () => {
		const table = await cli(["dQw4w9WgXcQ", "--list"], { fetch: multi() });
		expect(table.code).toBe(0);
		expect(table.stdout.split("\n")[0]).toBe("en      English                  manual");
		expect(table.stdout).toContain("\nen      English                  auto-generated\n");
		const json = await cli(["dQw4w9WgXcQ", "--list", "--json"], { fetch: multi() });
		expect(JSON.parse(json.stdout)).toHaveLength(6);
		const none = await cli(["jNQXAC9IVRw", "--list"], {
			fetch: youtube({ player: fixture("player-no-captions.json") }).fetch,
		});
		expect(none.stdout).toBe("No captions available.\n");
	});

	test("--metadata as text, markdown and JSON", async () => {
		const text = await cli(["jNQXAC9IVRw", "--metadata"]);
		expect(text.stdout).toStartWith(
			"ID: jNQXAC9IVRw\nURL: https://www.youtube.com/watch?v=jNQXAC9IVRw\nTitle: Me at the zoo\n",
		);
		expect(text.stdout).toContain("Duration: 0:19\n");
		const markdown = await cli(["jNQXAC9IVRw", "--metadata", "--md"]);
		expect(markdown.stdout).toStartWith(
			"# Me at the zoo\n\n- Source: https://www.youtube.com/watch?v=jNQXAC9IVRw\n",
		);
		const json = await cli(["jNQXAC9IVRw", "--metadata", "--json"]);
		expect(JSON.parse(json.stdout)).toMatchObject({ id: "jNQXAC9IVRw", duration: 19 });
	});

	test("--metadata lists chapters", async () => {
		const fetch = youtube({ player: fixture("player-chapters.json") }).fetch;
		const text = await cli(["aircAruvnKk", "--metadata"], { fetch });
		expect(text.stdout).toContain(
			"\n\nChapters:\n0:00 Introduction example\n1:07 Series preview\n",
		);
		const markdown = await cli(["aircAruvnKk", "--metadata", "--md"], { fetch });
		expect(markdown.stdout).toContain(
			"\n\n## Chapters\n\n- [0:00](https://www.youtube.com/watch?v=aircAruvnKk&t=0s) Introduction example\n",
		);
		const json = await cli(["aircAruvnKk", "--metadata", "--json"], { fetch });
		expect(JSON.parse(json.stdout).chapters).toHaveLength(12);
	});

	test("markdown has chapter headings", async () => {
		const fetch = youtube({ player: fixture("player-chapters.json") }).fetch;
		const markdown = await cli(["aircAruvnKk", "--md"], { fetch });
		expect(markdown.stdout).toContain(
			"## Transcript\n\n### [00:00](https://www.youtube.com/watch?v=aircAruvnKk&t=0s) Introduction example\n\n",
		);
	});

	test("--output writes a file and infers the format from its extension", async () => {
		const result = await cli(["jNQXAC9IVRw", "--output", "transcript.md"]);
		expect(result).toMatchObject({ code: 0, stdout: "", stderr: "" });
		expect(result.files["transcript.md"]).toStartWith("# Me at the zoo\n");
		expect((await cli(["jNQXAC9IVRw", "-o", "out.srt"])).files["out.srt"]).toStartWith("1\n");
		expect((await cli(["jNQXAC9IVRw", "-o", "out.webvtt"])).files["out.webvtt"]).toStartWith(
			"WEBVTT\n",
		);
		expect((await cli(["jNQXAC9IVRw", "-o", "out.txt", "--json"])).files["out.txt"]).toStartWith(
			"{",
		);
		expect((await cli(["jNQXAC9IVRw", "-o", "transcript"])).files.transcript).toStartWith(
			"All right",
		);
	});

	test("reads the URL from stdin", async () => {
		const result = await cli([], { readStdin: async () => "\n  https://youtu.be/jNQXAC9IVRw  \n" });
		expect(result.code).toBe(0);
		expect(result.stdout).toStartWith("All right");
	});

	test("accepts video IDs starting with a dash", async () => {
		const { fetch, calls } = youtube();
		expect((await cli(["-bcdefghijk", "-t"], { fetch })).code).toBe(0);
		expect(calls[0]?.url.searchParams.get("v")).toBe("-bcdefghijk");
		expect((await cli(["--", "-bcdefghijk"], { fetch })).code).toBe(0);
	});

	test("--verbose logs requests to stderr only", async () => {
		const result = await cli(["jNQXAC9IVRw", "--verbose"]);
		expect(result.stdout).toStartWith("All right");
		expect(result.stderr).toContain("readtube: GET https://www.youtube.com/watch → 200");
		expect(result.stderr).toContain(
			"readtube: POST https://www.youtube.com/youtubei/v1/player → 200",
		);
		expect(result.stderr).toContain("readtube: selected en (manual), 6 segments");
		expect(result.stderr).not.toContain("key=");
	});

	describe("errors go to stderr with exit codes", () => {
		test.each<[string, string[], Partial<CliIo>, number, string]>([
			["no input", [], {}, EXIT.USAGE, "No video URL or ID given."],
			[
				"empty stdin",
				[],
				{ readStdin: async () => "\n\n" },
				EXIT.USAGE,
				"No video URL or ID given.",
			],
			["unknown option", ["x", "--nope"], {}, EXIT.USAGE, "Unknown option '--nope'"],
			["missing option value", ["jNQXAC9IVRw", "--lang"], {}, EXIT.USAGE, "--lang"],
			[
				"srt with several videos",
				["jNQXAC9IVRw", "dQw4w9WgXcQ", "--srt"],
				{},
				EXIT.USAGE,
				"--srt takes one video at a time, or give --output a directory.",
			],
			[
				"two formats",
				["jNQXAC9IVRw", "--md", "--json"],
				{},
				EXIT.USAGE,
				"Use only one of --md, --json, --srt and --vtt.",
			],
			[
				"removed --format",
				["jNQXAC9IVRw", "--format", "json"],
				{},
				EXIT.USAGE,
				"--format was removed: use --md, --json, --srt or --vtt.",
			],
			[
				"removed -f",
				["jNQXAC9IVRw", "-f", "md"],
				{},
				EXIT.USAGE,
				"-f was removed: use --md, --json, --srt or --vtt.",
			],
			[
				"removed --translate=",
				["jNQXAC9IVRw", "--translate=fr"],
				{},
				EXIT.USAGE,
				"--translate was removed: YouTube refuses machine translations.",
			],
			[
				"removed --no-header",
				["jNQXAC9IVRw", "--md", "--no-header"],
				{},
				EXIT.USAGE,
				"--no-header was removed: Markdown always has the video details",
			],
			["bad timeout", ["jNQXAC9IVRw", "--timeout", "soon"], {}, EXIT.USAGE, "Invalid --timeout"],
			[
				"list and metadata",
				["jNQXAC9IVRw", "--list", "--metadata"],
				{},
				EXIT.USAGE,
				"either --list or --metadata",
			],
			[
				"invalid video",
				["https://example.com/watch?v=jNQXAC9IVRw"],
				{},
				EXIT.USAGE,
				"[INVALID_VIDEO_ID]",
			],
			[
				"missing language",
				["dQw4w9WgXcQ", "--lang", "cs"],
				{ fetch: multi() },
				EXIT.NOT_FOUND,
				"[LANGUAGE_NOT_AVAILABLE]",
			],
			[
				"no captions",
				["jNQXAC9IVRw"],
				{ fetch: youtube({ player: fixture("player-no-captions.json") }).fetch },
				EXIT.NOT_FOUND,
				"[TRANSCRIPTS_DISABLED]",
			],
			[
				"bot check",
				["jNQXAC9IVRw"],
				{ fetch: youtube({ player: fixture("player-bot.json") }).fetch },
				EXIT.BLOCKED,
				"[IP_BLOCKED]",
			],
			[
				"rate limit",
				["jNQXAC9IVRw"],
				{ fetch: youtube({ watch: status(429) }).fetch },
				EXIT.BLOCKED,
				"[RATE_LIMITED]",
			],
			[
				"network error",
				["jNQXAC9IVRw", "--timeout", "5"],
				{
					fetch: (async () => {
						throw new TypeError("getaddrinfo ENOTFOUND");
					}) as unknown as typeof fetch,
				},
				EXIT.NETWORK,
				"[NETWORK_ERROR]",
			],
			[
				"changed API",
				["jNQXAC9IVRw"],
				{ fetch: youtube({ watch: "<html></html>" }).fetch },
				EXIT.BAD_RESPONSE,
				"[API_CHANGED]",
			],
			["aborted", ["jNQXAC9IVRw"], { signal: AbortSignal.abort() }, EXIT.ABORTED, "[ABORTED]"],
		])(
			"%s",
			async (_name, argv, io, code, message) => {
				const result = await cli(argv, io);
				expect(result.code).toBe(code);
				expect(result.stdout).toBe("");
				expect(result.stderr).toStartWith("readtube: ");
				expect(result.stderr).toContain(message);
			},
			15_000,
		);
	});

	test("unexpected errors exit with 1", async () => {
		const result = await cli(["jNQXAC9IVRw"], {
			stdout: () => {
				throw new Error("disk full");
			},
		});
		expect(result.code).toBe(EXIT.ERROR);
		expect(result.stderr).toBe("readtube: unexpected error: disk full\n");
	});
});

/** A player endpoint that answers per video, from the request body. */
function playerFor(responses: Record<string, string>) {
	return youtube({
		player: (_url, call) => {
			const videoId = JSON.parse(call.body ?? "{}").videoId as string;
			return new Response(responses[videoId] ?? fixture("player-zoo.json"));
		},
	});
}

const requested = (calls: { body?: string }[]) =>
	calls.flatMap((call) => (call.body ? [JSON.parse(call.body).videoId as string] : []));

describe("several videos", () => {
	const two = ["jNQXAC9IVRw", "dQw4w9WgXcQ"];

	test("text puts a heading before each video", async () => {
		const { fetch, calls } = youtube();
		const result = await cli(two, { fetch });
		expect(result.code).toBe(EXIT.OK);
		expect(result.stderr).toBe("");
		expect(result.stdout).toStartWith(
			"==> Me at the zoo (https://www.youtube.com/watch?v=jNQXAC9IVRw) <==\nAll right",
		);
		expect(result.stdout).toContain(
			"all there is to say\n\n==> Me at the zoo (https://www.youtube.com/watch?v=dQw4w9WgXcQ) <==\nAll right",
		);
		expect(result.stdout).toEndWith("all there is to say\n");
		expect(requested(calls)).toEqual(two);
	});

	test("markdown separates videos with a rule, JSON is an array", async () => {
		const markdown = (await cli([...two, "--md"])).stdout;
		expect(markdown.split("\n\n---\n\n").map((part) => part.split("\n")[0])).toEqual([
			"# Me at the zoo",
			"# Me at the zoo",
		]);
		const json = JSON.parse((await cli([...two, "--json"])).stdout);
		expect(json.map((transcript: { video: { id: string } }) => transcript.video.id)).toEqual(two);
	});

	test("one video keeps its plain output, also when given twice", async () => {
		const { fetch, calls } = youtube();
		const twice = await cli(["jNQXAC9IVRw", "https://youtu.be/jNQXAC9IVRw", "--json"], {
			fetch,
		});
		expect(twice.stdout).toBe((await cli(["jNQXAC9IVRw", "--json"])).stdout);
		expect(requested(calls)).toEqual(["jNQXAC9IVRw"]);
	});

	test("reads one video per line from stdin", async () => {
		const result = await cli([], { readStdin: async () => "jNQXAC9IVRw\n\n dQw4w9WgXcQ \n" });
		expect(result.code).toBe(EXIT.OK);
		expect(result.stdout.match(/^==> /gm)).toHaveLength(2);
	});

	test("checks every input before the first request", async () => {
		const { fetch, calls } = youtube();
		const result = await cli(["jNQXAC9IVRw", "not a video"], { fetch });
		expect(result.code).toBe(EXIT.USAGE);
		expect(result.stderr).toContain("[INVALID_VIDEO_ID]");
		expect(calls).toHaveLength(0);
	});

	test("a failed video is reported and the others are printed", async () => {
		const { fetch } = playerFor({ dQw4w9WgXcQ: fixture("player-no-captions.json") });
		const result = await cli(["dQw4w9WgXcQ", "jNQXAC9IVRw"], { fetch });
		expect(result.code).toBe(EXIT.NOT_FOUND);
		expect(result.stderr).toBe(
			"readtube: dQw4w9WgXcQ: This video has no captions. [TRANSCRIPTS_DISABLED]\n",
		);
		expect(result.stdout).toStartWith(
			"==> Me at the zoo (https://www.youtube.com/watch?v=jNQXAC9IVRw)",
		);
		expect(result.stdout).not.toContain("dQw4w9WgXcQ");
	});

	test("a block stops the remaining videos", async () => {
		const { fetch, calls } = playerFor({ dQw4w9WgXcQ: fixture("player-bot.json") });
		const result = await cli(["jNQXAC9IVRw", "dQw4w9WgXcQ", "aircAruvnKk", "M9pvOiEDc0k"], {
			fetch,
		});
		expect(result.code).toBe(EXIT.BLOCKED);
		expect(result.stderr).toContain("readtube: dQw4w9WgXcQ: ");
		expect(result.stderr).toContain("[IP_BLOCKED]");
		expect(result.stderr).toEndWith("readtube: stopped; 2 more videos were not requested.\n");
		expect(requested(calls)).toEqual(["jNQXAC9IVRw", "dQw4w9WgXcQ"]);
		expect(result.stdout).toStartWith("==> Me at the zoo");
	});

	test("an unexpected error names its video too", async () => {
		const zoo = youtube().fetch;
		const fetch = (async (input: RequestInfo | URL, init?: RequestInit) =>
			String(input).includes("dQw4w9WgXcQ") ? undefined : zoo(input, init)) as typeof zoo;
		const result = await cli(["dQw4w9WgXcQ", "jNQXAC9IVRw"], { fetch });
		expect(result.code).toBe(EXIT.ERROR);
		expect(result.stderr).toStartWith("readtube: dQw4w9WgXcQ: unexpected error: ");
		expect(result.stdout).toStartWith("==> Me at the zoo");
	});

	test("nothing is written when every video fails", async () => {
		const { fetch } = playerFor({
			jNQXAC9IVRw: fixture("player-no-captions.json"),
			dQw4w9WgXcQ: fixture("player-no-captions.json"),
		});
		const result = await cli([...two, "-o", "out.txt"], { fetch });
		expect(result.code).toBe(EXIT.NOT_FOUND);
		expect(result.files).toEqual({});
		expect(result.stderr.split("\n").filter(Boolean)).toHaveLength(2);
	});

	test("--list and --metadata", async () => {
		const list = await cli([...two, "--list"]);
		expect(list.stdout).toStartWith("==> https://www.youtube.com/watch?v=jNQXAC9IVRw <==\nen");
		expect(list.stdout).toContain("\n\n==> https://www.youtube.com/watch?v=dQw4w9WgXcQ <==\nen");
		const metadata = JSON.parse((await cli([...two, "--metadata", "--json"])).stdout);
		expect(metadata.map((video: { id: string }) => video.id)).toEqual(two);
	});
});

/** An in-memory cache that records what the CLI does with it. */
function memoryCache() {
	const entries = new Map<string, string>();
	const writes: string[] = [];
	const cache: Cache = {
		get: async (key) => entries.get(key),
		set: async (key, value) => {
			writes.push(key);
			entries.set(key, value);
		},
	};
	return { cache, entries, writes };
}

describe("cache", () => {
	test("a cached transcript needs no requests, in any format", async () => {
		const { cache } = memoryCache();
		const first = await cli(["jNQXAC9IVRw"], { cache });
		const { fetch, calls } = youtube();
		const again = await cli(["https://youtu.be/jNQXAC9IVRw"], { cache, fetch });
		expect(again).toEqual(first);
		expect((await cli(["jNQXAC9IVRw", "--md", "-t"], { cache, fetch })).stdout).toStartWith(
			"# Me at the zoo",
		);
		expect(calls).toHaveLength(0);
	});

	test("the key holds the version and everything that selects the track", async () => {
		const { cache, writes } = memoryCache();
		await cli(["jNQXAC9IVRw", "--list"], { cache });
		await cli(["jNQXAC9IVRw", "-l", "en", "-g"], { cache, fetch: multi() });
		expect(writes.map((key) => JSON.parse(key))).toEqual([
			{ version: VERSION, mode: "list", id: "jNQXAC9IVRw" },
			{
				version: VERSION,
				mode: "transcript",
				id: "jNQXAC9IVRw",
				languages: ["en"],
				generatedOnly: true,
			},
		]);
		const { fetch, calls } = youtube();
		await cli(["jNQXAC9IVRw"], { cache, fetch });
		await cli(["jNQXAC9IVRw", "--lang", "en"], { cache, fetch });
		expect(requested(calls)).toEqual(["jNQXAC9IVRw", "jNQXAC9IVRw"]);
	});

	test("--no-cache fetches again and refreshes the entry", async () => {
		const { cache, writes } = memoryCache();
		await cli(["jNQXAC9IVRw"], { cache });
		const { fetch, calls } = youtube();
		expect((await cli(["jNQXAC9IVRw", "--no-cache"], { cache, fetch })).code).toBe(EXIT.OK);
		expect(requested(calls)).toEqual(["jNQXAC9IVRw"]);
		expect(writes).toHaveLength(2);
	});

	test("failures are not cached", async () => {
		const { cache, writes } = memoryCache();
		const fetch = youtube({ player: fixture("player-no-captions.json") }).fetch;
		expect((await cli(["jNQXAC9IVRw"], { cache, fetch })).code).toBe(EXIT.NOT_FOUND);
		expect(writes).toEqual([]);
	});

	test("a broken cache behaves like no cache", async () => {
		const expected = await cli(["jNQXAC9IVRw"]);
		const broken: Cache = {
			get: async () => {
				throw new Error("EACCES: permission denied");
			},
			set: async () => {
				throw new Error("EROFS: read-only file system");
			},
		};
		expect(await cli(["jNQXAC9IVRw"], { cache: broken })).toEqual(expected);
		for (const entry of ['{"video":', "null", '{"video":{"id":"x"}}', "[]"]) {
			const garbled: Cache = { get: async () => entry, set: async () => {} };
			expect(await cli(["jNQXAC9IVRw"], { cache: garbled })).toEqual(expected);
		}

		const verbose = await cli(["jNQXAC9IVRw", "-v"], { cache: broken });
		expect(verbose.stderr).toContain("readtube: cache read failed: EACCES: permission denied");
		expect(verbose.stderr).toContain("readtube: cache write failed: EROFS: read-only file system");
	});

	test("--verbose says when a result comes from the cache", async () => {
		const { cache } = memoryCache();
		await cli(["jNQXAC9IVRw"], { cache });
		const result = await cli(["jNQXAC9IVRw", "-v"], { cache });
		expect(result.stderr).toContain("readtube: from the cache\n");
		expect(result.stderr).not.toContain("GET ");
	});
});

describe("cli process", () => {
	const entry = fileURLToPath(new URL("../../src/cli/index.ts", import.meta.url));
	const spawn = (args: string[], stdin?: string) => {
		const result = Bun.spawnSync(["bun", entry, ...args], {
			stdin: stdin === undefined ? "ignore" : Buffer.from(stdin),
		});
		return {
			code: result.exitCode,
			stdout: result.stdout.toString(),
			stderr: result.stderr.toString(),
		};
	};

	test("--version", () => {
		expect(spawn(["--version"])).toEqual({ code: 0, stdout: `${VERSION}\n`, stderr: "" });
	});

	test("usage errors exit with 2 and keep stdout clean", () => {
		const result = spawn(["not a video"]);
		expect(result.code).toBe(2);
		expect(result.stdout).toBe("");
		expect(result.stderr).toContain("[INVALID_VIDEO_ID]");
	});

	test("reads stdin", () => {
		const result = spawn([], "https://example.com/not-youtube\n");
		expect(result.code).toBe(2);
		expect(result.stderr).toContain("example.com");
	});
});

describe("--output with a directory", () => {
	const two = ["jNQXAC9IVRw", "dQw4w9WgXcQ"];

	async function save(argv: string[], io: Partial<CliIo> = {}) {
		const made: string[] = [];
		const result = await cli(argv, {
			makeDirectory: async (path) => {
				made.push(path);
			},
			...io,
		});
		return { ...result, made };
	}

	function titled(title: string) {
		const player = JSON.parse(fixture("player-zoo.json"));
		player.videoDetails.title = title;
		return youtube({ player: JSON.stringify(player) }).fetch;
	}

	test("a path ending in a slash gets a file named after the video, and prints its path", async () => {
		const result = await save(["jNQXAC9IVRw", "--md", "-o", "downloads/"]);
		expect(result).toMatchObject({
			code: EXIT.OK,
			stdout: "downloads/Me at the zoo.md\n",
			stderr: "",
			made: ["downloads/"],
		});
		expect(result.files["downloads/Me at the zoo.md"]).toBe(
			(await cli(["jNQXAC9IVRw", "--md"])).stdout,
		);
	});

	test("an existing directory needs no slash, and its name picks no format", async () => {
		const result = await save(["jNQXAC9IVRw", "-o", "notes.md"], {
			isDirectory: async (path) => path === "notes.md",
		});
		expect(result.stdout).toBe("notes.md/Me at the zoo.txt\n");
		expect(result.files["notes.md/Me at the zoo.txt"]).toStartWith("All right");
	});

	test("a path that cannot be checked is a file", async () => {
		const result = await save(["jNQXAC9IVRw", "-o", "out.md"], {
			isDirectory: async () => {
				throw new Error("EACCES");
			},
		});
		expect(Object.keys(result.files)).toEqual(["out.md"]);
		expect(result.made).toEqual([]);
	});

	test("several videos get a file each, a repeated title gets a number", async () => {
		const result = await save([...two, "--json", "-o", "out/"]);
		expect(result.stdout).toBe("out/Me at the zoo.json\nout/Me at the zoo (2).json\n");
		const second = JSON.parse(result.files["out/Me at the zoo (2).json"] ?? "");
		expect(second.video.id).toBe("dQw4w9WgXcQ");
		expect(second.segments).toHaveLength(6);
	});

	test("subtitles of several videos", async () => {
		const result = await save([...two, "--srt", "-o", "C:\\Subtitles\\"]);
		expect(result.code).toBe(EXIT.OK);
		expect(Object.keys(result.files)).toEqual([
			"C:\\Subtitles\\Me at the zoo.srt",
			"C:\\Subtitles\\Me at the zoo (2).srt",
		]);
		expect(result.files["C:\\Subtitles\\Me at the zoo.srt"]).toStartWith("1\n");
	});

	test("a failed video gets no file, and nothing is created when all fail", async () => {
		const partial = await save([...two, "--md", "-o", "out/"], {
			fetch: playerFor({ dQw4w9WgXcQ: fixture("player-no-captions.json") }).fetch,
		});
		expect(partial.code).toBe(EXIT.NOT_FOUND);
		expect(partial.stdout).toBe("out/Me at the zoo.md\n");
		expect(Object.keys(partial.files)).toEqual(["out/Me at the zoo.md"]);

		const none = await save([...two, "--md", "-o", "out/"], {
			fetch: playerFor({
				jNQXAC9IVRw: fixture("player-no-captions.json"),
				dQw4w9WgXcQ: fixture("player-no-captions.json"),
			}).fetch,
		});
		expect(none.code).toBe(EXIT.NOT_FOUND);
		expect(none).toMatchObject({ stdout: "", files: {}, made: [] });
	});

	test("the title cannot leave the directory", async () => {
		const result = await save(["jNQXAC9IVRw", "--md", "-o", "out/"], {
			fetch: titled("../../etc/passwd"),
		});
		expect(Object.keys(result.files)).toEqual(["out/etc passwd.md"]);
		const dots = await save(["jNQXAC9IVRw", "--md", "-o", "out/"], { fetch: titled("..") });
		expect(Object.keys(dots.files)).toEqual(["out/jNQXAC9IVRw.md"]);
	});

	test.each(["--list", "--metadata"])("%s takes a file, not a directory", async (option) => {
		const { fetch, calls } = youtube();
		const result = await save(["jNQXAC9IVRw", option, "-o", "out/"], { fetch });
		expect(result.code).toBe(EXIT.USAGE);
		expect(result.stderr).toStartWith(
			`readtube: ${option} takes a file for --output, not a directory.`,
		);
		expect(calls).toHaveLength(0);
		expect(result).toMatchObject({ files: {}, made: [] });
	});
});

describe("fileName", () => {
	test.each([
		["Me at the zoo", "Me at the zoo"],
		['AC/DC: Live? <2024> | "Best"', "AC DC Live 2024 Best"],
		["back\\slash*star", "back slash star"],
		["../../etc/passwd", "etc passwd"],
		["  .hidden file.  ", "hidden file"],
		["Line\nbreak\ttab", "Line break tab"],
		["\u202egnp.exe", "gnp.exe"],
		["Příliš žluťoučký kůň 🐴", "Příliš žluťoučký kůň 🐴"],
		["Console", "Console"],
	])("%j → %j", (title, name) => {
		expect(fileName(title, "jNQXAC9IVRw")).toBe(name);
	});

	test.each([undefined, "", "???", "...", " / ", "CON", "nul.txt", "COM1", "lpt9"])(
		"%j falls back to the video ID",
		(title) => {
			expect(fileName(title, "jNQXAC9IVRw")).toBe("jNQXAC9IVRw");
		},
	);

	test("long titles are cut to 200 bytes, never inside a character", () => {
		expect(fileName("ž".repeat(150), "id")).toBe("ž".repeat(100));
		expect(fileName(`a${"🐴".repeat(60)}`, "id")).toBe(`a${"🐴".repeat(49)}`);
		expect(fileName(`${"a".repeat(199)} and more`, "id")).toBe("a".repeat(199));
	});
});
