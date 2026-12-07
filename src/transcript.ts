import { ReadTubeError } from "./errors.js";
import { formatTranscript } from "./formatters/index.js";
import type {
	FormatOptions,
	RequestOptions,
	Transcript,
	TranscriptOptions,
	TranscriptTrack,
	VideoMetadata,
} from "./types.js";
import {
	type CaptionInfo,
	type CaptionTrack,
	captionUrl,
	extractCaptions,
	originalLanguage,
	parseCaptions,
	type TranslationLanguage,
} from "./youtube/captions.js";
import {
	assertPlayable,
	createSession,
	extractMetadata,
	fetchCaptionData,
	fetchPlayerResponse,
	type PlayerResponse,
	type Session,
} from "./youtube/client.js";
import { parseVideoId } from "./youtube/video-id.js";

/**
 * Retrieves a transcript of a YouTube video.
 *
 * Without `languages`, the video's original language is used, preferring manually
 * created captions over automatic ones.
 *
 * @param input YouTube URL or video ID.
 * @throws {ReadTubeError}
 */
export async function getTranscript(
	input: string,
	options: TranscriptOptions = {},
): Promise<Transcript> {
	const { session, player, video } = await loadVideo(input, options);
	assertPlayable(player, session.videoId);

	const captions = extractCaptions(player, session.videoId);
	if (captions.tracks.length === 0) {
		throw new ReadTubeError("TRANSCRIPTS_DISABLED", "This video has no captions.", {
			videoId: session.videoId,
		});
	}

	const { track, translation } = selectTrack(captions, options, session.videoId);
	const url = captionUrl(track, session.videoId, translation?.languageCode);
	const body = await fetchCaptionData(session, url, translation !== undefined);
	const segments = parseCaptions(body, session.videoId);

	const transcript: Transcript = {
		video,
		language: translation?.language ?? track.language,
		languageCode: translation?.languageCode ?? track.languageCode,
		isGenerated: track.isGenerated,
		isTranslated: translation !== undefined,
		segments,
	};
	if (translation) transcript.translatedFrom = track.languageCode;
	return transcript;
}

/**
 * Retrieves a transcript as plain text. Shortcut for `getTranscript` + `formatTranscript(…, "text")`.
 *
 * @param input YouTube URL or video ID.
 * @throws {ReadTubeError}
 */
export async function getText(
	input: string,
	options: TranscriptOptions & Pick<FormatOptions, "timestamps"> = {},
): Promise<string> {
	const transcript = await getTranscript(input, options);
	return formatTranscript(transcript, "text", { timestamps: options.timestamps ?? false });
}

/**
 * Lists the caption tracks available for a video. Returns an empty array when the
 * video has no captions.
 *
 * @param input YouTube URL or video ID.
 * @throws {ReadTubeError}
 */
export async function listTranscripts(
	input: string,
	options: RequestOptions = {},
): Promise<TranscriptTrack[]> {
	const { session, player } = await loadVideo(input, options);
	assertPlayable(player, session.videoId);
	return extractCaptions(player, session.videoId).tracks.map(
		({ language, languageCode, isGenerated, isTranslatable, translationLanguages }) => ({
			language,
			languageCode,
			isGenerated,
			isTranslatable,
			translationLanguages,
		}),
	);
}

/**
 * Retrieves video details (title, channel, duration, …) as reported by YouTube.
 *
 * @param input YouTube URL or video ID.
 * @throws {ReadTubeError}
 */
export async function getVideoMetadata(
	input: string,
	options: RequestOptions = {},
): Promise<VideoMetadata> {
	const { session, player, video } = await loadVideo(input, options);
	if (player.videoDetails === undefined) {
		assertPlayable(player, session.videoId);
		throw new ReadTubeError("VIDEO_UNAVAILABLE", "YouTube returned no details for this video.", {
			videoId: session.videoId,
		});
	}
	return video;
}

interface LoadedVideo {
	session: Session;
	player: PlayerResponse;
	video: VideoMetadata;
}

/** Fetches the player response once per operation; everything else is derived from it. */
async function loadVideo(input: string, options: RequestOptions): Promise<LoadedVideo> {
	const videoId = parseVideoId(input);
	const session = createSession(videoId, options);
	const player = await fetchPlayerResponse(session);
	return { session, player, video: extractMetadata(videoId, player) };
}

export interface TrackSelection {
	track: CaptionTrack;
	translation?: TranslationLanguage;
}

/**
 * Picks the caption track for the given options.
 *
 * - `languages` are tried in order; within a language, manual captions win unless
 *   `preferGenerated` is set. A bare code matches regional variants ("en" → "en-GB"),
 *   a regional code also matches the bare code ("pt-BR" → "pt").
 * - Without `languages`, the original language of the video is used.
 * - With `translateTo`, a native track in the target language is preferred over a
 *   machine translation.
 */
export function selectTrack(
	captions: CaptionInfo,
	options: Pick<
		TranscriptOptions,
		"languages" | "preferGenerated" | "generatedOnly" | "translateTo"
	>,
	videoId: string,
): TrackSelection {
	const pool = options.generatedOnly
		? captions.tracks.filter((track) => track.isGenerated)
		: captions.tracks;
	const available = describeTracks(captions.tracks);
	if (pool.length === 0) {
		throw new ReadTubeError(
			"TRANSCRIPT_NOT_FOUND",
			`This video has no automatically generated captions. Available: ${available}.`,
			{ videoId, availableLanguages: languageCodes(captions.tracks) },
		);
	}

	const preferGenerated = options.generatedOnly === true || options.preferGenerated === true;
	const target = options.translateTo?.trim() || undefined;
	if (target !== undefined) {
		const native = findTrack(pool, [target], preferGenerated);
		if (native) return { track: native };
	}

	const languages = (options.languages ?? []).map((code) => code.trim()).filter(Boolean);
	let track: CaptionTrack | undefined;
	if (languages.length > 0) {
		track = findTrack(pool, languages, preferGenerated);
		if (track === undefined) {
			const kind = options.generatedOnly ? "automatic captions" : "captions";
			throw new ReadTubeError(
				"LANGUAGE_NOT_AVAILABLE",
				`No ${kind} in the requested language (${languages.join(", ")}). Available: ${available}.`,
				{ videoId, availableLanguages: languageCodes(pool) },
			);
		}
	} else {
		const original = originalLanguage(captions);
		const fallback = captions.tracks[captions.defaultTrackIndex ?? -1];
		track =
			(original === undefined ? undefined : findTrack(pool, [original], preferGenerated)) ??
			(fallback !== undefined && pool.includes(fallback) ? fallback : undefined) ??
			pool[0];
	}
	if (track === undefined) throw new Error("unreachable: empty track pool");
	if (target === undefined) return { track };

	const translation = captions.translationLanguages
		.map((language) => ({ language, rank: matchRank(target, language.languageCode) }))
		.filter((entry) => entry.rank !== undefined)
		.sort((a, b) => (a.rank ?? 0) - (b.rank ?? 0))[0]?.language;
	if (!track.isTranslatable || translation === undefined) {
		const offered = captions.translationLanguages.map((language) => language.languageCode);
		throw new ReadTubeError(
			"TRANSLATION_NOT_AVAILABLE",
			track.isTranslatable
				? `YouTube does not offer translation into "${target}". Offered: ${offered.join(", ") || "none"}.`
				: `The ${track.languageCode} captions cannot be translated, and there are no captions in "${target}".`,
			{ videoId, availableLanguages: offered },
		);
	}
	return { track, translation };
}

function findTrack(
	tracks: CaptionTrack[],
	languages: string[],
	preferGenerated: boolean,
): CaptionTrack | undefined {
	for (const requested of languages) {
		const candidates = tracks
			.map((track, index) => ({ track, index, rank: matchRank(requested, track.languageCode) }))
			.filter((candidate) => candidate.rank !== undefined)
			.sort(
				(a, b) =>
					Number(a.track.isGenerated !== preferGenerated) -
						Number(b.track.isGenerated !== preferGenerated) ||
					(a.rank ?? 0) - (b.rank ?? 0) ||
					a.index - b.index,
			);
		if (candidates[0]) return candidates[0].track;
	}
	return undefined;
}

/** Legacy codes YouTube still uses for some languages. */
const LANGUAGE_ALIASES: Readonly<Record<string, string>> = {
	he: "iw",
	iw: "he",
	id: "in",
	in: "id",
	yi: "ji",
	ji: "yi",
};

/** 0 = exact match, 1 = same language with or without region, undefined = no match. */
function matchRank(requested: string, available: string): number | undefined {
	const want = normalizeCode(requested);
	const have = normalizeCode(available);
	if (want === have || LANGUAGE_ALIASES[want] === have) return 0;
	const wantBase = want.split("-")[0] ?? want;
	const haveBase = have.split("-")[0] ?? have;
	if (want === wantBase && haveBase === want) return 1;
	if (want !== wantBase && have === haveBase && have === wantBase) return 1;
	return undefined;
}

function normalizeCode(code: string): string {
	return code.trim().toLowerCase().replaceAll("_", "-");
}

function languageCodes(tracks: CaptionTrack[]): string[] {
	return [...new Set(tracks.map((track) => track.languageCode))];
}

function describeTracks(tracks: CaptionTrack[]): string {
	return tracks
		.map((track) => `${track.languageCode}${track.isGenerated ? " (auto-generated)" : ""}`)
		.join(", ");
}
