/**
 * Live tests against YouTube. They verify that YouTube's current API still works with
 * ReadTube and are skipped unless READTUBE_LIVE=1 is set:
 *
 *   bun run test:live
 *
 * They make 22 requests in total, up to 30 when YouTube shows a cookie consent page. Do not
 * run them in CI: datacenter IPs are often blocked by YouTube, which would make the results
 * meaningless.
 */
import { describe, expect, test } from "bun:test";
import {
	formatTranscript,
	getTranscript,
	getVideoMetadata,
	isReadTubeError,
	listTranscripts,
} from "../../src/index.js";
import { DEFAULT_TIMEOUT_MS } from "../../src/youtube/config.js";

const live = process.env.READTUBE_LIVE === "1";
/** Longer than the library's own limit, so a slow operation fails with ReadTube's TIMEOUT error. */
const timeout = DEFAULT_TIMEOUT_MS + 5_000;

/** "Me at the zoo": manual English and German captions, no automatic captions. */
const ZOO = "https://www.youtube.com/watch?v=jNQXAC9IVRw";
/** A TED talk with manual captions in many languages and automatic English captions. */
const TED = "https://youtu.be/arj7oStGLkU";
/** Manual captions in five languages plus automatic English captions. */
const MUSIC = "dQw4w9WgXcQ";

describe.skipIf(!live)("live YouTube", () => {
	test(
		"manual captions in the original language",
		async () => {
			const transcript = await getTranscript(ZOO);
			expect(transcript.video.title).toBe("Me at the zoo");
			expect(transcript.languageCode).toBe("en");
			expect(transcript.isGenerated).toBe(false);
			expect(transcript.segments.length).toBeGreaterThan(3);
			expect(formatTranscript(transcript, "text")).toContain("elephants");
		},
		timeout,
	);

	test(
		"automatic captions",
		async () => {
			const transcript = await getTranscript(MUSIC, { generatedOnly: true });
			expect(transcript.isGenerated).toBe(true);
			expect(transcript.languageCode).toBe("en");
			expect(transcript.segments.length).toBeGreaterThan(10);
		},
		timeout,
	);

	test(
		"explicit language with regional fallback",
		async () => {
			const transcript = await getTranscript(TED, { languages: ["cs"] });
			expect(transcript.languageCode).toBe("cs");
			expect(transcript.isGenerated).toBe(false);
			const german = await getTranscript(MUSIC, { languages: ["de"] });
			expect(german.languageCode).toBe("de-DE");
		},
		timeout + DEFAULT_TIMEOUT_MS,
	);

	test(
		"original language of an auto-dubbed video",
		async () => {
			// Auto-dubbed into ~20 languages, each with its own automatic captions.
			const transcript = await getTranscript("https://www.youtube.com/watch?v=dt3hHcPEEFQ");
			expect(transcript.languageCode).toBe("en-US");
		},
		timeout,
	);

	test(
		"track list",
		async () => {
			const tracks = await listTranscripts(TED);
			expect(tracks.some((track) => track.languageCode === "cs" && !track.isGenerated)).toBe(true);
			expect(tracks.some((track) => track.languageCode === "en" && track.isGenerated)).toBe(true);
		},
		timeout,
	);

	test(
		"metadata",
		async () => {
			const metadata = await getVideoMetadata(ZOO);
			expect(metadata).toMatchObject({
				id: "jNQXAC9IVRw",
				title: "Me at the zoo",
				author: "jawed",
				channelId: "UC4QobU6STFB0P71PMvOGN5A",
				duration: 19,
			});
		},
		timeout,
	);

	test(
		"machine translation (YouTube currently refuses these with HTTP 429)",
		async () => {
			const transcript = await getTranscript(MUSIC, { translateTo: "fr" }).catch(
				(error: unknown) => {
					// Only YouTube's refusal of the translated track passes. selectTrack throws the same
					// code without a request when it finds no translation languages, which means the
					// player response changed.
					if (isReadTubeError(error, "TRANSLATION_NOT_AVAILABLE") && error.status === 429) {
						return undefined;
					}
					throw error;
				},
			);
			if (transcript === undefined) return;
			expect(transcript.isTranslated).toBe(true);
			console.log("machine translation works again");
		},
		timeout,
	);
});
