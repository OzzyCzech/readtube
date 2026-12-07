// Runtime-agnostic smoke test of the installed package (Node.js, Bun, Deno).
// Run by scripts/smoke.ts from a directory where the packed tarball is installed.
import {
	formatTranscript,
	getTranscript,
	isReadTubeError,
	listTranscripts,
	parseVideoId,
	TRANSCRIPT_FORMATS,
	VERSION,
} from "readtube";

const runtime = globalThis.Deno ? "deno" : globalThis.Bun ? "bun" : "node";

function assert(condition, message) {
	if (!condition) throw new Error(`[${runtime}] ${message}`);
}

const watch = '<script>ytcfg.set({"INNERTUBE_API_KEY":"AIzaSyTEST_KEY"});</script>';
const player = JSON.stringify({
	playabilityStatus: { status: "OK" },
	videoDetails: {
		videoId: "jNQXAC9IVRw",
		title: "Me at the zoo",
		author: "jawed",
		lengthSeconds: "19",
	},
	captions: {
		playerCaptionsTracklistRenderer: {
			captionTracks: [
				{
					baseUrl: "https://www.youtube.com/api/timedtext?v=jNQXAC9IVRw&lang=en",
					name: { runs: [{ text: "English" }] },
					languageCode: "en",
					isTranslatable: false,
				},
			],
		},
	},
});
const captions = JSON.stringify({
	events: [
		{ tStartMs: 1200, dDurationMs: 2160, segs: [{ utf8: "All right, so here we are" }] },
		{ tStartMs: 12616, dDurationMs: 1751, segs: [{ utf8: "and that&#39;s cool" }] },
	],
});

const requested = [];
const fetch = async (input, init = {}) => {
	const url = new URL(String(input));
	requested.push(`${init.method ?? "GET"} ${url.pathname}`);
	assert(url.origin === "https://www.youtube.com", `unexpected request to ${url.origin}`);
	const body =
		url.pathname === "/watch" ? watch : url.pathname === "/youtubei/v1/player" ? player : captions;
	return new Response(body, { status: 200 });
};

assert(/^\d+\.\d+\.\d+/.test(VERSION), "VERSION is exported");
assert(parseVideoId("https://youtu.be/jNQXAC9IVRw?t=5") === "jNQXAC9IVRw", "parseVideoId");

const transcript = await getTranscript("https://www.youtube.com/watch?v=jNQXAC9IVRw", { fetch });
assert(
	requested.join(",") === "GET /watch,POST /youtubei/v1/player,GET /api/timedtext",
	requested.join(","),
);
assert(transcript.video.title === "Me at the zoo", "metadata");
assert(transcript.segments[1].text === "and that's cool", "entity decoding");
assert(transcript.segments[1].start === 12.616, "times in seconds");

for (const format of TRANSCRIPT_FORMATS) {
	assert(formatTranscript(transcript, format).length > 0, `format ${format}`);
}
assert(formatTranscript(transcript, "srt").includes("00:00:01,200 --> 00:00:03,360"), "srt timing");
assert((await listTranscripts("jNQXAC9IVRw", { fetch })).length === 1, "listTranscripts");

try {
	await getTranscript("https://evil.example/watch?v=jNQXAC9IVRw", { fetch });
	assert(false, "invalid URL accepted");
} catch (error) {
	assert(isReadTubeError(error, "INVALID_VIDEO_ID"), `typed error, got ${error}`);
}

console.log(`✓ ${runtime}: readtube ${VERSION} works`);
