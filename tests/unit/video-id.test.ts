import { describe, expect, test } from "bun:test";
import { parseVideoId, ReadTubeError } from "../../src/index.js";

const ID = "dQw4w9WgXcQ";

describe("parseVideoId", () => {
	test.each([
		[ID],
		[`  ${ID}\n`],
		["-abc_DEF123"],
		[`https://www.youtube.com/watch?v=${ID}`],
		[`https://youtube.com/watch?v=${ID}`],
		[`http://www.youtube.com/watch?v=${ID}`],
		[`www.youtube.com/watch?v=${ID}`],
		[`youtube.com/watch?v=${ID}`],
		[`https://m.youtube.com/watch?v=${ID}`],
		[`https://music.youtube.com/watch?v=${ID}&list=RDAMVM`],
		[`https://www.youtube.com/watch?feature=share&v=${ID}&t=42s`],
		[`https://www.youtube.com/watch?v=${ID}&list=PL123&index=2#t=1m`],
		[`https://WWW.YouTube.com/watch?v=${ID}`],
		[`https://youtu.be/${ID}`],
		[`https://youtu.be/${ID}?si=abcdef&t=10`],
		[`youtu.be/${ID}`],
		[`https://www.youtube.com/shorts/${ID}`],
		[`https://youtube.com/shorts/${ID}?feature=share`],
		[`https://www.youtube.com/embed/${ID}?start=30`],
		[`https://www.youtube-nocookie.com/embed/${ID}`],
		[`https://www.youtube.com/live/${ID}?feature=shared`],
		[`https://www.youtube.com/v/${ID}`],
	])("accepts %p", (input) => {
		const expected = input.includes("-abc_DEF123") ? "-abc_DEF123" : ID;
		expect(parseVideoId(input)).toBe(expected);
	});

	test.each([
		[""],
		["   "],
		["dQw4w9WgXc"],
		["dQw4w9WgXcQQ"],
		["dQw4w9WgX!Q"],
		[`${ID}&t=10`],
		[`https://www.youtube.com/watch?v=short`],
		[`https://www.youtube.com/watch`],
		[`https://www.youtube.com/channel/UC4QobU6STFB0P71PMvOGN5A`],
		[`https://www.youtube.com/playlist?list=PL123`],
		[`https://www.youtube.com/@channel`],
		[`https://evil.com/watch?v=${ID}`],
		[`https://youtube.com.evil.com/watch?v=${ID}`],
		[`https://evilyoutube.com/watch?v=${ID}`],
		[`https://www.youtube.com@evil.com/watch?v=${ID}`],
		[`https://user:pass@www.youtube.com/watch?v=${ID}`],
		[`https://www.youtube.com:8080/watch?v=${ID}`],
		[`ftp://www.youtube.com/watch?v=${ID}`],
		[`javascript:alert(1)//www.youtube.com/watch?v=${ID}`],
		[`file:///etc/passwd`],
		[`https://youtu.be/`],
		[`https://www.youtube.com/watch?v=${ID} extra`],
	])("rejects %p", (input) => {
		expect(() => parseVideoId(input)).toThrow(ReadTubeError);
		try {
			parseVideoId(input);
		} catch (error) {
			expect((error as ReadTubeError).code).toBe("INVALID_VIDEO_ID");
		}
	});

	test("never treats non-strings as IDs", () => {
		expect(() => parseVideoId(undefined as unknown as string)).toThrow(ReadTubeError);
	});
});
