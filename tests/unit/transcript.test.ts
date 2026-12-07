import { describe, expect, test } from "bun:test";
import {
	getText,
	getTranscript,
	getVideoMetadata,
	isReadTubeError,
	listTranscripts,
	ReadTubeError,
	type ReadTubeErrorCode,
} from "../../src/index.js";
import { extractApiKey, parsePlayerResponse } from "../../src/youtube/client.js";
import { fixture, mockFetch, status, youtube } from "../helpers.js";

const ZOO = "https://www.youtube.com/watch?v=jNQXAC9IVRw";
const fast = { retries: 0 };

async function codeOf(promise: Promise<unknown>): Promise<ReadTubeErrorCode | string> {
	try {
		await promise;
	} catch (error) {
		return isReadTubeError(error) ? error.code : `not a ReadTubeError: ${error}`;
	}
	return "resolved";
}

describe("getTranscript", () => {
	test("fetches the watch page, the player response and the captions", async () => {
		const { fetch, calls } = youtube();
		const transcript = await getTranscript(ZOO, { fetch });

		expect(calls.map((call) => `${call.method} ${call.url.pathname}`)).toEqual([
			"GET /watch",
			"POST /youtubei/v1/player",
			"GET /api/timedtext",
		]);
		expect(calls[0]?.url.searchParams.get("v")).toBe("jNQXAC9IVRw");
		expect(calls[1]?.url.searchParams.get("key")).toBe("AIzaSyTEST_KEY-0123456789abcdefghijklm");
		expect(JSON.parse(calls[1]?.body ?? "{}")).toEqual({
			context: { client: { clientName: "ANDROID", clientVersion: "20.10.38", hl: "en" } },
			videoId: "jNQXAC9IVRw",
		});
		expect(calls[2]?.url.searchParams.get("fmt")).toBe("json3");
		expect(calls[2]?.url.searchParams.get("lang")).toBe("en");
		expect(calls[2]?.url.searchParams.has("tlang")).toBe(false);
		expect(calls[0]?.headers.get("accept-language")).toStartWith("en-US");

		expect(transcript).toMatchObject({
			video: {
				id: "jNQXAC9IVRw",
				url: ZOO,
				title: "Me at the zoo",
				author: "jawed",
				channelId: "UC4QobU6STFB0P71PMvOGN5A",
				duration: 19,
			},
			language: "English",
			languageCode: "en",
			isGenerated: false,
			isTranslated: false,
		});
		expect(transcript.translatedFrom).toBeUndefined();
		expect(transcript.segments).toHaveLength(6);
		expect(transcript.segments[3]).toEqual({
			text: "and that's cool",
			start: 12.616,
			duration: 1.751,
		});
	});

	test("falls back to XML captions", async () => {
		const { fetch } = youtube({ captions: fixture("zoo-en.srv1.xml") });
		const transcript = await getTranscript("jNQXAC9IVRw", { fetch });
		expect(transcript.segments[3]?.text).toBe("and that's cool");
	});

	test("selects languages and reports automatic captions", async () => {
		const { fetch, calls } = youtube({
			player: fixture("player-multi.json"),
			captions: fixture("asr-en.json3"),
		});
		const transcript = await getTranscript("https://youtu.be/dQw4w9WgXcQ", {
			fetch,
			generatedOnly: true,
		});
		expect(transcript.isGenerated).toBe(true);
		expect(transcript.language).toBe("English");
		expect(calls[2]?.url.searchParams.get("caps")).toBe("asr");

		await getTranscript("dQw4w9WgXcQ", { fetch, languages: ["cs", "ja"] });
		expect(calls[5]?.url.searchParams.get("lang")).toBe("ja");
	});

	test("picks the original language of auto-dubbed videos", async () => {
		const { fetch, calls } = youtube({ player: fixture("player-dubbed.json") });
		const transcript = await getTranscript("dt3hHcPEEFQ", { fetch });
		expect(calls[2]?.url.searchParams.get("lang")).toBe("en-US");
		expect(transcript).toMatchObject({
			languageCode: "en-US",
			language: "English (United States)",
			isGenerated: false,
		});
	});

	test("requests and labels machine translations", async () => {
		const { fetch, calls } = youtube({ player: fixture("player-multi.json") });
		const transcript = await getTranscript("dQw4w9WgXcQ", { fetch, translateTo: "fr" });
		expect(calls[2]?.url.searchParams.get("tlang")).toBe("fr");
		expect(transcript).toMatchObject({
			language: "French",
			languageCode: "fr",
			isTranslated: true,
			translatedFrom: "en",
			isGenerated: false,
		});
	});

	test("explains that YouTube refuses machine translations with HTTP 429", async () => {
		const { fetch } = youtube({
			player: fixture("player-multi.json"),
			captions: status(429, "<html>Sorry</html>"),
		});
		const error = await getTranscript("dQw4w9WgXcQ", { fetch, translateTo: "fr" }).catch((e) => e);
		expect(error).toBeInstanceOf(ReadTubeError);
		expect(error.code).toBe("TRANSLATION_NOT_AVAILABLE");
		expect(error.status).toBe(429);
	});

	test.each<[string, Record<string, string | Response>, ReadTubeErrorCode]>([
		["no captions", { player: fixture("player-no-captions.json") }, "TRANSCRIPTS_DISABLED"],
		["bot check", { player: fixture("player-bot.json") }, "IP_BLOCKED"],
		["age restriction", { player: fixture("player-age.json") }, "AGE_RESTRICTED"],
		["unavailable video", { player: fixture("player-unavailable.json") }, "VIDEO_UNAVAILABLE"],
		["unplayable video", { player: fixture("player-unplayable.json") }, "VIDEO_UNAVAILABLE"],
		["PO token caption URL", { player: fixture("player-po-token.json") }, "PO_TOKEN_REQUIRED"],
		["empty caption response", { captions: "" }, "PO_TOKEN_REQUIRED"],
		["malformed captions", { captions: "oops" }, "INVALID_RESPONSE"],
		["CAPTCHA page", { watch: fixture("recaptcha.html") }, "IP_BLOCKED"],
		["changed watch page", { watch: "<html>nothing here</html>" }, "API_CHANGED"],
		["empty player response", { player: "" }, "INVALID_RESPONSE"],
		["invalid player JSON", { player: "{oops" }, "INVALID_RESPONSE"],
		["unexpected player JSON", { player: '"text"' }, "INVALID_RESPONSE"],
		["changed player response", { player: '{"something":"else"}' }, "API_CHANGED"],
		[
			"HTTP 429 on the watch page",
			{ watch: status(429, "", { "Retry-After": "120" }) },
			"RATE_LIMITED",
		],
		["HTTP 429 on the player", { player: status(429) }, "RATE_LIMITED"],
		["HTTP 429 on the captions", { captions: status(429) }, "RATE_LIMITED"],
		["HTTP 404", { watch: status(404) }, "NETWORK_ERROR"],
		["HTTP 503", { player: status(503) }, "NETWORK_ERROR"],
	])("maps %s to a typed error", async (_name, routes, code) => {
		const { fetch } = youtube(routes);
		expect(await codeOf(getTranscript("jNQXAC9IVRw", { fetch, ...fast }))).toBe(code);
	});

	test("includes the video ID, status and Retry-After in errors", async () => {
		const { fetch } = youtube({ watch: status(429, "", { "Retry-After": "120" }) });
		const error = await getTranscript("jNQXAC9IVRw", { fetch }).catch((e) => e);
		expect(error).toMatchObject({
			code: "RATE_LIMITED",
			videoId: "jNQXAC9IVRw",
			status: 429,
			retryAfter: 120,
		});
		expect(error.name).toBe("ReadTubeError");
		expect(error).toBeInstanceOf(Error);
	});

	test("rejects invalid input without any request", async () => {
		const { fetch, calls } = youtube();
		expect(await codeOf(getTranscript("https://evil.com/watch?v=jNQXAC9IVRw", { fetch }))).toBe(
			"INVALID_VIDEO_ID",
		);
		expect(calls).toHaveLength(0);
	});

	test("never requests anything outside www.youtube.com", async () => {
		const { fetch, calls } = youtube({ player: fixture("player-multi.json") });
		await getTranscript("https://m.youtube.com/shorts/dQw4w9WgXcQ?feature=share", { fetch });
		expect(calls.every((call) => call.url.origin === "https://www.youtube.com")).toBe(true);
	});
});

describe("consent", () => {
	test("accepts the consent page with a cookie and retries once", async () => {
		let watchRequests = 0;
		const { fetch, calls } = youtube({
			watch: () =>
				new Response(++watchRequests === 1 ? fixture("consent.html") : fixture("watch.html")),
		});
		await getTranscript("jNQXAC9IVRw", { fetch });
		expect(calls[0]?.headers.get("cookie")).toBeNull();
		expect(calls[1]?.headers.get("cookie")).toBe("CONSENT=YES+cb.20210328-17-p0.en+FX+417");
		expect(calls[2]?.headers.get("cookie")).toContain("CONSENT=YES+");
	});

	test("fails when the consent page cannot be accepted", async () => {
		expect(
			await codeOf(
				getTranscript("jNQXAC9IVRw", {
					fetch: youtube({ watch: fixture("consent-invalid.html") }).fetch,
				}),
			),
		).toBe("CONSENT_REQUIRED");
		expect(
			await codeOf(
				getTranscript("jNQXAC9IVRw", { fetch: youtube({ watch: fixture("consent.html") }).fetch }),
			),
		).toBe("CONSENT_REQUIRED");
	});

	test("does not mistake a regular page mentioning consent for the consent wall", () => {
		const html = `${fixture("watch.html")}"savePreferenceUrl":"https://consent.youtube.com/save?continue=x"`;
		expect(extractApiKey(html, "x")).toBe("AIzaSyTEST_KEY-0123456789abcdefghijklm");
	});

	test("forwards cookies set by YouTube within the operation", async () => {
		const headers = new Headers();
		headers.append("Set-Cookie", "YSC=abc123; Domain=.youtube.com; Path=/; Secure; HttpOnly");
		headers.append("Set-Cookie", "VISITOR_INFO1_LIVE=xyz; Domain=.youtube.com; Path=/");
		const { fetch, calls } = youtube({
			watch: () => new Response(fixture("watch.html"), { headers }),
		});
		await getTranscript("jNQXAC9IVRw", { fetch });
		expect(calls[1]?.headers.get("cookie")).toBe("YSC=abc123; VISITOR_INFO1_LIVE=xyz");
	});
});

describe("network behaviour", () => {
	test("retries transient failures a bounded number of times", async () => {
		let failures = 2;
		const { fetch, calls } = youtube({
			player: () => (failures-- > 0 ? status(503) : new Response(fixture("player-zoo.json"))),
		});
		await getTranscript("jNQXAC9IVRw", { fetch, retries: 2 });
		expect(calls.filter((call) => call.url.pathname === "/youtubei/v1/player")).toHaveLength(3);
	});

	test("gives up after the retry budget", async () => {
		const { fetch, calls } = mockFetch(() => {
			throw new TypeError("fetch failed");
		});
		const error = await getTranscript("jNQXAC9IVRw", { fetch, retries: 1 }).catch((e) => e);
		expect(error.code).toBe("NETWORK_ERROR");
		expect(error.cause).toBeInstanceOf(TypeError);
		expect(calls).toHaveLength(2);
	});

	test("never retries HTTP 429", async () => {
		const { fetch, calls } = youtube({ watch: status(429) });
		await getTranscript("jNQXAC9IVRw", { fetch, retries: 3 }).catch(() => {});
		expect(calls).toHaveLength(1);
	});

	test("times out", async () => {
		const { fetch } = mockFetch(
			(_url, _call) =>
				new Promise<Response>(() => {
					/* never resolves */
				}),
		);
		const slowFetch = ((input: RequestInfo | URL, init?: RequestInit) =>
			new Promise<Response>((_resolve, reject) => {
				fetch(input, init);
				init?.signal?.addEventListener("abort", () => reject(init.signal?.reason));
			})) as typeof globalThis.fetch;
		expect(await codeOf(getTranscript("jNQXAC9IVRw", { fetch: slowFetch, timeout: 20 }))).toBe(
			"TIMEOUT",
		);
	});

	test("can be aborted", async () => {
		const controller = new AbortController();
		controller.abort();
		const { fetch, calls } = youtube();
		expect(await codeOf(getTranscript("jNQXAC9IVRw", { fetch, signal: controller.signal }))).toBe(
			"ABORTED",
		);
		expect(calls).toHaveLength(0);
	});

	test("aborts while waiting for a retry", async () => {
		const controller = new AbortController();
		const { fetch } = youtube({ watch: status(500) });
		const promise = getTranscript("jNQXAC9IVRw", { fetch, signal: controller.signal, retries: 5 });
		setTimeout(() => controller.abort(), 10);
		expect(await codeOf(promise)).toBe("ABORTED");
	});
});

describe("getText", () => {
	test("returns plain text", async () => {
		const text = await getText(ZOO, { fetch: youtube().fetch });
		expect(text).toStartWith("All right, so here we are, in front of the elephants the cool thing");
		expect(text).not.toContain("Me at the zoo");
	});

	test("supports timestamps", async () => {
		const text = await getText(ZOO, { fetch: youtube().fetch, timestamps: true });
		expect(text.split("\n")[0]).toBe(
			"[00:01] All right, so here we are, in front of the elephants",
		);
	});
});

describe("listTranscripts", () => {
	test("lists tracks without download URLs", async () => {
		const tracks = await listTranscripts("dQw4w9WgXcQ", {
			fetch: youtube({ player: fixture("player-multi.json") }).fetch,
		});
		expect(tracks).toHaveLength(6);
		expect(tracks[1]).toMatchObject({
			language: "English",
			languageCode: "en",
			isGenerated: true,
			isTranslatable: true,
		});
		expect(Object.keys(tracks[0] ?? {}).sort()).toEqual([
			"isGenerated",
			"isTranslatable",
			"language",
			"languageCode",
			"translationLanguages",
		]);
	});

	test("returns an empty list when there are no captions", async () => {
		const { fetch, calls } = youtube({ player: fixture("player-no-captions.json") });
		expect(await listTranscripts("jNQXAC9IVRw", { fetch })).toEqual([]);
		expect(calls).toHaveLength(2);
	});
});

describe("getVideoMetadata", () => {
	test("returns only what YouTube reports", async () => {
		const metadata = await getVideoMetadata("jNQXAC9IVRw", { fetch: youtube().fetch });
		expect(metadata).toEqual({
			id: "jNQXAC9IVRw",
			url: ZOO,
			title: "Me at the zoo",
			author: "jawed",
			channelId: "UC4QobU6STFB0P71PMvOGN5A",
			duration: 19,
			thumbnail: expect.stringMatching(/^https:\/\/i\.ytimg\.com\/vi\/jNQXAC9IVRw\//),
			description: expect.stringContaining("Microplastics"),
		});
	});

	test("works for age-restricted videos", async () => {
		const metadata = await getVideoMetadata("Ac9_test-01", {
			fetch: youtube({ player: fixture("player-age.json") }).fetch,
		});
		expect(metadata).toEqual({
			id: "Ac9_test-01",
			url: "https://www.youtube.com/watch?v=Ac9_test-01",
			title: "Age restricted test video",
			author: "Test Channel",
			channelId: "UCtestchannel000000000000",
			duration: 120,
		});
	});

	test("reports why details are missing", async () => {
		expect(
			await codeOf(
				getVideoMetadata("jNQXAC9IVRw", {
					fetch: youtube({ player: fixture("player-bot.json") }).fetch,
				}),
			),
		).toBe("IP_BLOCKED");
		expect(
			await codeOf(
				getVideoMetadata("jNQXAC9IVRw", {
					fetch: youtube({ player: '{"playabilityStatus":{"status":"OK"}}' }).fetch,
				}),
			),
		).toBe("VIDEO_UNAVAILABLE");
	});
});

describe("parsePlayerResponse", () => {
	test("accepts a response with only playability status", () => {
		expect(
			parsePlayerResponse('{"playabilityStatus":{"status":"OK"}}', "x").playabilityStatus?.status,
		).toBe("OK");
	});
});
