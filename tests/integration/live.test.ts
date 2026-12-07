/**
 * Live tests against YouTube. They verify that YouTube's current API still works with
 * ReadTube and are skipped unless READTUBE_LIVE=1 is set:
 *
 *   bun run test:live
 *
 * They make about 25 requests in total. The weekly workflow (.github/workflows/live.yml)
 * runs them from GitHub's datacenter IPs, which YouTube often blocks; it sets
 * READTUBE_LIVE_ALLOW_BLOCKED=1 so that a block is reported as a warning instead of a
 * failure. Run without it, a block fails the test.
 */
import { describe, expect, test } from "bun:test";
import { appendFileSync } from "node:fs";
import {
	formatTranscript,
	getTranscript,
	getVideoMetadata,
	isReadTubeError,
	listTranscripts,
	type ReadTubeErrorCode,
} from "../../src/index.js";

const live = process.env.READTUBE_LIVE === "1";
const allowBlocked = process.env.READTUBE_LIVE_ALLOW_BLOCKED === "1";
const timeout = 30_000;

/**
 * Codes that describe the network the requests come from, not ReadTube. PO_TOKEN_REQUIRED and
 * CONSENT_REQUIRED are left out: they mean that YouTube changed, which these tests exist to catch.
 */
const BLOCKED: ReadonlySet<ReadTubeErrorCode> = new Set(["IP_BLOCKED", "RATE_LIMITED"]);

/** A live test; with READTUBE_LIVE_ALLOW_BLOCKED=1 a block becomes a GitHub Actions warning. */
function liveTest(name: string, run: () => Promise<void>): void {
	test(
		name,
		async () => {
			try {
				await run();
			} catch (error) {
				if (!allowBlocked || !isReadTubeError(error) || !BLOCKED.has(error.code)) throw error;
				console.log(`::warning title=Live test blocked (${error.code})::${name}: ${error.message}`);
				const summary = process.env.GITHUB_STEP_SUMMARY;
				if (summary) appendFileSync(summary, `- Blocked (${error.code}): ${name}\n`);
			}
		},
		timeout,
	);
}

/** "Me at the zoo": manual English and German captions, no automatic captions. */
const ZOO = "https://www.youtube.com/watch?v=jNQXAC9IVRw";
/** A TED talk with manual captions in many languages and automatic English captions. */
const TED = "https://youtu.be/arj7oStGLkU";
/** Manual captions in five languages plus automatic English captions. */
const MUSIC = "dQw4w9WgXcQ";

describe.skipIf(!live)("live YouTube", () => {
	liveTest("manual captions in the original language", async () => {
		const transcript = await getTranscript(ZOO);
		expect(transcript.video.title).toBe("Me at the zoo");
		expect(transcript.languageCode).toBe("en");
		expect(transcript.isGenerated).toBe(false);
		expect(transcript.segments.length).toBeGreaterThan(3);
		expect(formatTranscript(transcript, "text")).toContain("elephants");
	});

	liveTest("automatic captions", async () => {
		const transcript = await getTranscript(MUSIC, { generatedOnly: true });
		expect(transcript.isGenerated).toBe(true);
		expect(transcript.languageCode).toBe("en");
		expect(transcript.segments.length).toBeGreaterThan(10);
	});

	liveTest("explicit language with regional fallback", async () => {
		const transcript = await getTranscript(TED, { languages: ["cs"] });
		expect(transcript.languageCode).toBe("cs");
		expect(transcript.isGenerated).toBe(false);
		const german = await getTranscript(MUSIC, { languages: ["de"] });
		expect(german.languageCode).toBe("de-DE");
	});

	liveTest("original language of an auto-dubbed video", async () => {
		// Auto-dubbed into ~20 languages, each with its own automatic captions.
		const transcript = await getTranscript("https://www.youtube.com/watch?v=dt3hHcPEEFQ");
		expect(transcript.languageCode).toBe("en-US");
	});

	liveTest("track list", async () => {
		const tracks = await listTranscripts(TED);
		expect(tracks.some((track) => track.languageCode === "cs" && !track.isGenerated)).toBe(true);
		expect(tracks.some((track) => track.languageCode === "en" && track.isGenerated)).toBe(true);
	});

	liveTest("metadata", async () => {
		const metadata = await getVideoMetadata(ZOO);
		expect(metadata).toMatchObject({
			id: "jNQXAC9IVRw",
			title: "Me at the zoo",
			author: "jawed",
			channelId: "UC4QobU6STFB0P71PMvOGN5A",
			duration: 19,
		});
	});

	liveTest("machine translation (YouTube currently refuses these with HTTP 429)", async () => {
		try {
			const transcript = await getTranscript(MUSIC, { translateTo: "fr" });
			expect(transcript.isTranslated).toBe(true);
			console.log("machine translation works again");
		} catch (error) {
			if (!isReadTubeError(error, "TRANSLATION_NOT_AVAILABLE")) throw error;
		}
	});
});
