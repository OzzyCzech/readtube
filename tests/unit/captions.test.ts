import { describe, expect, test } from "bun:test";
import { ReadTubeError } from "../../src/errors.js";
import {
	type CaptionTrack,
	captionUrl,
	decodeEntities,
	extractCaptions,
	normalizeSegments,
	normalizeText,
	originalLanguage,
	parseCaptions,
} from "../../src/youtube/captions.js";
import type { PlayerResponse } from "../../src/youtube/client.js";
import { fixture } from "../helpers.js";

const player = (name: string) => JSON.parse(fixture(name)) as PlayerResponse;

function codeOf(fn: () => unknown): string | undefined {
	try {
		fn();
	} catch (error) {
		return error instanceof ReadTubeError ? error.code : `not a ReadTubeError: ${error}`;
	}
	return undefined;
}

describe("extractCaptions", () => {
	test("reads manual and generated tracks with translation languages", () => {
		const info = extractCaptions(player("player-multi.json"), "dQw4w9WgXcQ");
		expect(info.tracks.map((t) => `${t.languageCode}:${t.isGenerated ? "asr" : "manual"}`)).toEqual(
			["en:manual", "en:asr", "de-DE:manual", "ja:manual", "pt-BR:manual", "es-419:manual"],
		);
		const asr = info.tracks[1] as CaptionTrack;
		expect(asr.language).toBe("English");
		expect(asr.isTranslatable).toBe(true);
		expect(asr.translationLanguages).toContain("ja");
		expect(info.translationLanguages).toHaveLength(18);
		expect(info.translationLanguages[0]).toEqual({ languageCode: "ar", language: "Arabic" });
	});

	test("returns no tracks when captions are missing", () => {
		expect(extractCaptions(player("player-no-captions.json"), "x").tracks).toEqual([]);
	});

	test("reports a changed track structure", () => {
		const broken = {
			captions: { playerCaptionsTracklistRenderer: { captionTracks: [{ name: {} }] } },
		};
		expect(codeOf(() => extractCaptions(broken, "x"))).toBe("API_CHANGED");
	});

	test("ignores malformed translation languages", () => {
		const data = {
			captions: {
				playerCaptionsTracklistRenderer: {
					captionTracks: [
						{
							baseUrl: "/api/timedtext?v=x",
							languageCode: "en",
							name: { simpleText: "English" },
							isTranslatable: true,
						},
					],
					translationLanguages: [
						null,
						{ languageName: {} },
						{ languageCode: "cs", languageName: { simpleText: "Czech" } },
					],
				},
			},
		};
		const info = extractCaptions(data, "x");
		expect(info.translationLanguages).toEqual([{ languageCode: "cs", language: "Czech" }]);
		expect(info.tracks[0]?.translationLanguages).toEqual(["cs"]);
	});
});

describe("originalLanguage", () => {
	test("uses the language of the automatic captions", () => {
		expect(originalLanguage(extractCaptions(player("player-multi.json"), "x"))).toBe("en");
		expect(originalLanguage(extractCaptions(player("player-cs.json"), "x"))).toBe("cs");
	});

	test("uses the original audio track of auto-dubbed videos", () => {
		// Every dub has its own automatic captions; the first one is Arabic.
		const info = extractCaptions(player("player-dubbed.json"), "dt3hHcPEEFQ");
		expect(info.tracks[0]?.languageCode).toBe("ar");
		expect(info.audioLanguage).toBe("en-US");
		expect(originalLanguage(info)).toBe("en-US");
	});

	test("falls back to the default audio track without streaming data", () => {
		const data = player("player-dubbed.json");
		delete data.streamingData;
		expect(originalLanguage(extractCaptions(data, "x"))).toBe("en-US");
	});

	test("does not guess from several automatic tracks", () => {
		const data = player("player-dubbed.json");
		delete data.streamingData;
		const renderer = data.captions?.playerCaptionsTracklistRenderer as { audioTracks: object[] };
		renderer.audioTracks = renderer.audioTracks.map((track) => ({
			...track,
			audioTrackId: undefined,
		}));
		expect(originalLanguage(extractCaptions(data, "x"))).toBeUndefined();
	});

	test("does not treat YouTube's default track as the original language", () => {
		// The default caption track follows the interface language, not the video.
		const info = extractCaptions(player("player-zoo.json"), "x");
		expect(info.defaultTrackIndex).toBe(0);
		expect(originalLanguage(info)).toBeUndefined();
	});

	test("is unknown when there is nothing to go by", () => {
		const track = {
			language: "German",
			languageCode: "de",
			isGenerated: false,
			isTranslatable: false,
			translationLanguages: [],
			baseUrl: "",
		};
		expect(
			originalLanguage({
				tracks: [track, { ...track, languageCode: "fr" }],
				translationLanguages: [],
			}),
		).toBeUndefined();
		expect(originalLanguage({ tracks: [track], translationLanguages: [] })).toBe("de");
	});
});

describe("captionUrl", () => {
	const track = (baseUrl: string): CaptionTrack => ({
		language: "English",
		languageCode: "en",
		isGenerated: false,
		isTranslatable: true,
		translationLanguages: [],
		baseUrl,
	});

	test("requests JSON and optionally a translation", () => {
		const url = new URL(
			captionUrl(track("https://www.youtube.com/api/timedtext?v=x&lang=en&fmt=srv3"), "x", "de"),
		);
		expect(url.searchParams.get("fmt")).toBe("json3");
		expect(url.searchParams.get("tlang")).toBe("de");
		expect(url.searchParams.get("lang")).toBe("en");
	});

	test("resolves relative URLs against YouTube", () => {
		expect(captionUrl(track("/api/timedtext?v=x"), "x")).toStartWith(
			"https://www.youtube.com/api/timedtext?",
		);
	});

	test.each([
		["https://evil.com/api/timedtext?v=x"],
		["http://www.youtube.com/api/timedtext?v=x"],
		["https://www.youtube.com/redirect?q=https://evil.com"],
		["https://www.youtube.com.evil.com/api/timedtext"],
		["//evil.com/api/timedtext"],
	])("refuses to fetch %p", (baseUrl) => {
		expect(codeOf(() => captionUrl(track(baseUrl), "x"))).toBe("API_CHANGED");
	});

	test("reports tracks that need a PO token", () => {
		const info = extractCaptions(player("player-po-token.json"), "jNQXAC9IVRw");
		expect(codeOf(() => captionUrl(info.tracks[0] as CaptionTrack, "jNQXAC9IVRw"))).toBe(
			"PO_TOKEN_REQUIRED",
		);
	});
});

describe("parseCaptions", () => {
	const expected = [
		{ text: "All right, so here we are, in front of the elephants", start: 1.2, duration: 2.16 },
		{
			text: "the cool thing about these guys is that they have really...",
			start: 5.318,
			duration: 2.656,
		},
		{ text: "really really long trunks", start: 7.974, duration: 4.642 },
		{ text: "and that's cool", start: 12.616, duration: 1.751 },
		{ text: "(baaaaaaaaaaahhh!!)", start: 14.421, duration: 1.312 },
		{ text: "and that's pretty much all there is to say", start: 16.881, duration: 2 },
	];

	test.each([["zoo-en.json3"], ["zoo-en.srv1.xml"], ["zoo-en.srv3.xml"]])(
		"%s gives the same segments as every other format",
		(name) => {
			expect(parseCaptions(fixture(name))).toEqual(expected);
		},
	);

	test("joins word-level automatic captions and skips line-break events", () => {
		const segments = parseCaptions(fixture("asr-en.json3"));
		expect(segments[0]).toEqual({ text: "so in", start: 12.559, duration: 4.48 });
		expect(segments[1]).toEqual({
			text: "college I was a government major which",
			start: 14.36,
			duration: 5.28,
		});
		expect(
			segments.every((segment) => segment.text.trim() === segment.text && segment.text !== ""),
		).toBe(true);
	});

	test("handles a track without events", () => {
		expect(parseCaptions('{"wireMagic":"pb3"}')).toEqual([]);
		expect(
			parseCaptions('<?xml version="1.0" encoding="utf-8" ?><transcript></transcript>'),
		).toEqual([]);
	});

	test("skips empty and self-closing XML cues", () => {
		const xml =
			'<transcript><text start="1" dur="1"/><text start="2" dur="1">  </text><text start="3">Hi</text></transcript>';
		expect(parseCaptions(xml)).toEqual([{ text: "Hi", start: 3, duration: 0 }]);
	});

	test.each([["not captions"], ["{broken json"], ['{"something":"else"}'], ["[1,2,3]"]])(
		"rejects malformed data %p",
		(body) => {
			expect(codeOf(() => parseCaptions(body, "x"))).toBe("INVALID_RESPONSE");
		},
	);
});

describe("normalizeText", () => {
	test.each([
		["that&#39;s", "that's"],
		["that&amp;#39;s", "that&#39;s"],
		["Tom &amp; Jerry", "Tom & Jerry"],
		["&lt;i&gt;italic&lt;/i&gt;", "italic"],
		['<font color="#E5E5E5">grey</font> words', "grey words"],
		["<b>bold</b> and <i>italic</i>", "bold and italic"],
		["line one\nline two", "line one line two"],
		["  lots   of\tspace  ", "lots of space"],
		["\u200b\u200bzero\u200b width\uFEFF", "zero width"],
		["a < b and c > d", "a < b and c > d"],
		["&#x1F600; &unknown; &nbsp;", "😀 &unknown;"],
		["[Music]", "[Music]"],
	])("%p → %p", (input, output) => {
		expect(normalizeText(input)).toBe(output);
	});

	test("decodes numeric entities safely", () => {
		expect(decodeEntities("&#0; &#1114112; &#65;")).toBe("&#0; &#1114112; A");
	});
});

describe("normalizeSegments", () => {
	test("drops cues that repeat the previous text at the same time", () => {
		const segments = normalizeSegments([
			{ text: "We are trapped", start: 0, duration: 1.8 },
			{ text: "We are trapped\u200b", start: 0, duration: 2.2 },
			{ text: "inside this house", start: 2.5, duration: 2 },
		]);
		expect(segments).toEqual([
			{ text: "We are trapped", start: 0, duration: 2.2 },
			{ text: "inside this house", start: 2.5, duration: 2 },
		]);
	});

	test("keeps legitimately repeated speech", () => {
		const segments = normalizeSegments([
			{ text: "No.", start: 0, duration: 1 },
			{ text: "No.", start: 1, duration: 1 },
			{ text: "No.", start: 5, duration: 1 },
			{ text: "Yes", start: 6, duration: 1 },
			{ text: "No.", start: 7, duration: 1 },
		]);
		expect(segments.map((s) => s.start)).toEqual([0, 1, 5, 6, 7]);
	});

	test("keeps repeated lines of overlapping automatic captions", () => {
		// Automatic captions stay on screen until the next line has scrolled in, so
		// consecutive cues overlap even when the speaker repeats a sentence.
		const segments = normalizeSegments([
			{ text: "come on come on", start: 12.559, duration: 4.48 },
			{ text: "come on come on", start: 14.36, duration: 5.28 },
		]);
		expect(segments).toHaveLength(2);
	});

	test("rounds to milliseconds and clamps negatives", () => {
		expect(normalizeSegments([{ text: "x", start: -1, duration: 0.1 + 0.2 }])).toEqual([
			{ text: "x", start: 0, duration: 0.3 },
		]);
	});
});
