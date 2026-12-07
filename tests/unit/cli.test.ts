import { describe, expect, test } from "bun:test";
import { fileURLToPath } from "node:url";
import { type CliIo, EXIT, HELP, run } from "../../src/cli/run.js";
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

	test("--format json writes nothing but JSON", async () => {
		const result = await cli(["jNQXAC9IVRw", "--format", "json"]);
		const data = JSON.parse(result.stdout);
		expect(data.video.title).toBe("Me at the zoo");
		expect(data.segments).toHaveLength(6);
	});

	test.each([
		["markdown", "# Me at the zoo\n"],
		["md", "# Me at the zoo\n"],
		["srt", "1\n00:00:01,200 --> 00:00:03,360\n"],
		["vtt", "WEBVTT\n\n00:00:01.200"],
		["webvtt", "WEBVTT\n\n"],
		["TEXT", "All right"],
	])("--format %s", async (format, start) => {
		const result = await cli(["jNQXAC9IVRw", "-f", format]);
		expect(result.code).toBe(0);
		expect(result.stdout).toStartWith(start);
	});

	test("--timestamps and --no-header", async () => {
		expect((await cli(["jNQXAC9IVRw", "-t"])).stdout).toStartWith("[00:01] All right");
		const markdown = await cli([
			"jNQXAC9IVRw",
			"--format",
			"markdown",
			"--timestamps",
			"--no-header",
		]);
		expect(markdown.stdout).toStartWith(
			"- [00:01](https://www.youtube.com/watch?v=jNQXAC9IVRw&t=1s) All right",
		);
	});

	test("--lang accepts comma-separated and repeated values", async () => {
		const { fetch, calls } = youtube({ player: fixture("player-multi.json") });
		await cli(["dQw4w9WgXcQ", "--lang", "cs, ja", "--format", "json"], { fetch });
		expect(calls[2]?.url.searchParams.get("lang")).toBe("ja");
		await cli(["dQw4w9WgXcQ", "-l", "cs", "-l", "de"], { fetch });
		expect(calls[5]?.url.searchParams.get("lang")).toBe("de-DE");
	});

	test("--generated-only, --prefer-generated and --translate", async () => {
		const { fetch, calls } = youtube({ player: fixture("player-multi.json") });
		await cli(["dQw4w9WgXcQ", "--generated-only"], { fetch });
		expect(calls[2]?.url.searchParams.get("caps")).toBe("asr");
		await cli(["dQw4w9WgXcQ", "--prefer-generated"], { fetch });
		expect(calls[5]?.url.searchParams.get("caps")).toBe("asr");
		const translated = await cli(["dQw4w9WgXcQ", "--translate", "fr", "-f", "json"], { fetch });
		expect(calls[8]?.url.searchParams.get("tlang")).toBe("fr");
		expect(JSON.parse(translated.stdout)).toMatchObject({ languageCode: "fr", isTranslated: true });
	});

	test("--list as a table and as JSON", async () => {
		const table = await cli(["dQw4w9WgXcQ", "--list"], { fetch: multi() });
		expect(table.code).toBe(0);
		expect(table.stdout.split("\n")[0]).toBe(
			"en      English                  manual          translatable",
		);
		expect(table.stdout).toContain("en      English                  auto-generated  translatable");
		const json = await cli(["dQw4w9WgXcQ", "--list", "--format", "json"], { fetch: multi() });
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
		const markdown = await cli(["jNQXAC9IVRw", "--metadata", "-f", "md"]);
		expect(markdown.stdout).toStartWith(
			"# Me at the zoo\n\n- Source: https://www.youtube.com/watch?v=jNQXAC9IVRw\n",
		);
		const json = await cli(["jNQXAC9IVRw", "--metadata", "-f", "json"]);
		expect(JSON.parse(json.stdout)).toMatchObject({ id: "jNQXAC9IVRw", duration: 19 });
	});

	test("--metadata lists chapters", async () => {
		const fetch = youtube({ player: fixture("player-chapters.json") }).fetch;
		const text = await cli(["aircAruvnKk", "--metadata"], { fetch });
		expect(text.stdout).toContain(
			"\n\nChapters:\n0:00 Introduction example\n1:07 Series preview\n",
		);
		const markdown = await cli(["aircAruvnKk", "--metadata", "-f", "md"], { fetch });
		expect(markdown.stdout).toContain(
			"\n\n## Chapters\n\n- [0:00](https://www.youtube.com/watch?v=aircAruvnKk&t=0s) Introduction example\n",
		);
		const json = await cli(["aircAruvnKk", "--metadata", "-f", "json"], { fetch });
		expect(JSON.parse(json.stdout).chapters).toHaveLength(12);
	});

	test("markdown has chapter headings unless --no-chapters", async () => {
		const fetch = youtube({ player: fixture("player-chapters.json") }).fetch;
		const markdown = await cli(["aircAruvnKk", "-f", "md"], { fetch });
		expect(markdown.stdout).toContain(
			"## Transcript\n\n### [00:00](https://www.youtube.com/watch?v=aircAruvnKk&t=0s) Introduction example\n\n",
		);
		const plain = await cli(["aircAruvnKk", "-f", "md", "--no-chapters"], { fetch });
		expect(plain.code).toBe(EXIT.OK);
		expect(plain.stdout).not.toContain("###");
	});

	test("--output writes a file and infers the format from its extension", async () => {
		const result = await cli(["jNQXAC9IVRw", "--output", "transcript.md"]);
		expect(result).toMatchObject({ code: 0, stdout: "", stderr: "" });
		expect(result.files["transcript.md"]).toStartWith("# Me at the zoo\n");
		expect((await cli(["jNQXAC9IVRw", "-o", "out.srt"])).files["out.srt"]).toStartWith("1\n");
		expect(
			(await cli(["jNQXAC9IVRw", "-o", "out.txt", "-f", "json"])).files["out.txt"],
		).toStartWith("{");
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
			["two inputs", ["jNQXAC9IVRw", "dQw4w9WgXcQ"], {}, EXIT.USAGE, "single video"],
			["unknown format", ["jNQXAC9IVRw", "-f", "pdf"], {}, EXIT.USAGE, 'Unknown format "pdf"'],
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
