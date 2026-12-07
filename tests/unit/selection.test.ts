import { describe, expect, test } from "bun:test";
import { ReadTubeError } from "../../src/errors.js";
import { selectTrack } from "../../src/transcript.js";
import type { TranscriptOptions } from "../../src/types.js";
import {
	type CaptionInfo,
	type CaptionTrack,
	extractCaptions,
} from "../../src/youtube/captions.js";
import { fixture } from "../helpers.js";

const multi = extractCaptions(JSON.parse(fixture("player-multi.json")), "dQw4w9WgXcQ");
const czech = extractCaptions(JSON.parse(fixture("player-cs.json")), "2iIjSufmnnA");
const dubbed = extractCaptions(JSON.parse(fixture("player-dubbed.json")), "dt3hHcPEEFQ");
const zoo = extractCaptions(JSON.parse(fixture("player-zoo.json")), "jNQXAC9IVRw");

function track(languageCode: string, isGenerated = false, isTranslatable = true): CaptionTrack {
	return {
		language: languageCode,
		languageCode,
		isGenerated,
		isTranslatable,
		translationLanguages: [],
		baseUrl: "",
	};
}

function info(tracks: CaptionTrack[], extra: Partial<CaptionInfo> = {}): CaptionInfo {
	return { tracks, translationLanguages: [], ...extra };
}

function pick(captions: CaptionInfo, options: TranscriptOptions = {}): string {
	const { track: selected, translation } = selectTrack(captions, options, "x");
	return `${selected.languageCode}:${selected.isGenerated ? "asr" : "manual"}${translation ? `→${translation.languageCode}` : ""}`;
}

function errorOf(captions: CaptionInfo, options: TranscriptOptions): ReadTubeError {
	try {
		selectTrack(captions, options, "x");
	} catch (error) {
		if (error instanceof ReadTubeError) return error;
	}
	throw new Error("expected a ReadTubeError");
}

describe("selectTrack", () => {
	test("defaults to manual captions in the original language", () => {
		expect(pick(multi)).toBe("en:manual");
	});

	test("defaults to automatic captions when they are the only ones", () => {
		expect(pick(czech)).toBe("cs:asr");
	});

	test("defaults to the original language of auto-dubbed videos", () => {
		expect(pick(dubbed)).toBe("en-US:manual");
		expect(pick(dubbed, { generatedOnly: true })).toBe("en:asr");
		expect(pick(dubbed, { languages: ["ja"], generatedOnly: true })).toBe("ja:asr");
	});

	test("defaults to YouTube's default track when the original language is unknown", () => {
		expect(pick(zoo)).toBe("en:manual");
	});

	test("preferGenerated and generatedOnly pick automatic captions", () => {
		expect(pick(multi, { preferGenerated: true })).toBe("en:asr");
		expect(pick(multi, { generatedOnly: true })).toBe("en:asr");
	});

	test("preferGenerated falls back to manual captions", () => {
		expect(pick(multi, { languages: ["ja"], preferGenerated: true })).toBe("ja:manual");
	});

	test("respects the order of language preferences", () => {
		expect(pick(multi, { languages: ["cs", "ja", "en"] })).toBe("ja:manual");
		expect(pick(multi, { languages: ["en", "ja"] })).toBe("en:manual");
	});

	test("a bare code matches regional variants and vice versa", () => {
		expect(pick(multi, { languages: ["de"] })).toBe("de-DE:manual");
		expect(pick(multi, { languages: ["pt"] })).toBe("pt-BR:manual");
		expect(pick(multi, { languages: ["es"] })).toBe("es-419:manual");
		expect(pick(info([track("en")]), { languages: ["en-US"] })).toBe("en:manual");
	});

	test("prefers an exact regional match and never crosses regions", () => {
		expect(pick(info([track("pt-PT"), track("pt-BR")]), { languages: ["pt-BR"] })).toBe(
			"pt-BR:manual",
		);
		expect(errorOf(info([track("pt-PT")]), { languages: ["pt-BR"] }).code).toBe(
			"LANGUAGE_NOT_AVAILABLE",
		);
	});

	test("manual regional captions win over automatic captions of the bare language", () => {
		expect(pick(info([track("en", true), track("en-GB")]), { languages: ["en"] })).toBe(
			"en-GB:manual",
		);
	});

	test("matching is case-insensitive and accepts underscores and legacy codes", () => {
		expect(pick(multi, { languages: ["PT_br"] })).toBe("pt-BR:manual");
		expect(pick(info([track("iw")]), { languages: ["he"] })).toBe("iw:manual");
	});

	test("reports unavailable languages with the available ones", () => {
		const error = errorOf(multi, { languages: ["cs", "sk"] });
		expect(error.code).toBe("LANGUAGE_NOT_AVAILABLE");
		expect(error.message).toContain("cs, sk");
		expect(error.message).toContain("en (auto-generated)");
		expect(error.availableLanguages).toEqual(["en", "de-DE", "ja", "pt-BR", "es-419"]);
	});

	test("generatedOnly never returns manual captions", () => {
		expect(errorOf(multi, { languages: ["ja"], generatedOnly: true }).code).toBe(
			"LANGUAGE_NOT_AVAILABLE",
		);
		expect(errorOf(info([track("en")]), { generatedOnly: true }).code).toBe("TRANSCRIPT_NOT_FOUND");
	});

	test("falls back to the default track, then the first track", () => {
		expect(pick(info([track("de"), track("fr")], { defaultTrackIndex: 1 }))).toBe("fr:manual");
		expect(pick(info([track("de"), track("fr")]))).toBe("de:manual");
	});

	describe("translateTo", () => {
		test("returns a native track in the target language as-is", () => {
			expect(pick(multi, { translateTo: "ja" })).toBe("ja:manual");
			expect(pick(multi, { languages: ["en"], translateTo: "de" })).toBe("de-DE:manual");
		});

		test("translates the selected track", () => {
			expect(pick(multi, { translateTo: "fr" })).toBe("en:manual→fr");
			expect(pick(multi, { translateTo: "ko", generatedOnly: true })).toBe("en:asr→ko");
			expect(pick(multi, { languages: ["ja"], translateTo: "fr" })).toBe("ja:manual→fr");
		});

		test("maps regional targets to the offered language", () => {
			expect(pick(multi, { translateTo: "zh-Hant" })).toBe("en:manual→zh-Hant");
			expect(pick(multi, { translateTo: "fr-CA" })).toBe("en:manual→fr");
		});

		test("refuses languages YouTube does not offer", () => {
			const error = errorOf(multi, { translateTo: "cs" });
			expect(error.code).toBe("TRANSLATION_NOT_AVAILABLE");
			expect(error.availableLanguages).toContain("fr");
		});

		test("refuses untranslatable tracks", () => {
			expect(errorOf(czech, { translateTo: "en" }).code).toBe("TRANSLATION_NOT_AVAILABLE");
			const captions = info([track("de", false, false)], {
				translationLanguages: [{ languageCode: "en", language: "English" }],
			});
			expect(errorOf(captions, { translateTo: "en" }).message).toContain("cannot be translated");
		});
	});
});
