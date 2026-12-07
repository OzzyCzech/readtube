import { afterAll, describe, expect, test } from "bun:test";
import { existsSync, mkdtempSync, readdirSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { CACHE_TTL, cacheDirectory, fileCache } from "../../src/cli/cache.js";

const root = mkdtempSync(join(tmpdir(), "readtube-cache-"));
let count = 0;
const directory = () => join(root, String(++count));

afterAll(() => rmSync(root, { recursive: true, force: true }));

describe("cacheDirectory", () => {
	const home = join("/", "home", "me");

	test.each<[string, Record<string, string>, string, string]>([
		[
			"READTUBE_CACHE_DIR wins",
			{ READTUBE_CACHE_DIR: "/tmp/rt", XDG_CACHE_HOME: "/x" },
			"linux",
			"/tmp/rt",
		],
		["XDG_CACHE_HOME", { XDG_CACHE_HOME: "/x" }, "darwin", join("/x", "readtube")],
		["Linux", {}, "linux", join(home, ".cache", "readtube")],
		["macOS", {}, "darwin", join(home, "Library", "Caches", "readtube")],
		["Windows", { LOCALAPPDATA: "C:\\Local" }, "win32", join("C:\\Local", "readtube", "Cache")],
		[
			"Windows without LOCALAPPDATA",
			{},
			"win32",
			join(home, "AppData", "Local", "readtube", "Cache"),
		],
		[
			"empty variables are ignored",
			{ READTUBE_CACHE_DIR: "", XDG_CACHE_HOME: "" },
			"linux",
			join(home, ".cache", "readtube"),
		],
	])("%s", (_name, env, platform, expected) => {
		expect(cacheDirectory(env, platform, home)).toBe(expected);
	});
});

describe("fileCache", () => {
	test("stores and returns values, creating the directory", async () => {
		const dir = directory();
		const cache = fileCache(dir);
		expect(await cache.get("a")).toBeUndefined();
		await cache.set("a", '{"value":1}');
		expect(await cache.get("a")).toBe('{"value":1}');
		expect(await cache.get("b")).toBeUndefined();
		await cache.set("a", '{"value":2}');
		expect(await cache.get("a")).toBe('{"value":2}');
		expect(readdirSync(dir)).toEqual([expect.stringMatching(/^[0-9a-f]{64}\.json$/)]);
	});

	test("an expired entry is a miss", async () => {
		const dir = directory();
		await fileCache(dir, 1000).set("a", "x");
		expect(await fileCache(dir, 1000, () => Date.now() + 500).get("a")).toBe("x");
		expect(await fileCache(dir, 1000, () => Date.now() + 2000).get("a")).toBeUndefined();
	});

	test("the first write removes expired entries and leaves other files alone", async () => {
		const dir = directory();
		const cache = fileCache(dir);
		await cache.set("old", "x");
		const [entry] = readdirSync(dir);
		const past = new Date(Date.now() - CACHE_TTL - 60_000);
		const stale = `${"a".repeat(64)}.json.1b2c-3d.tmp`;
		writeFileSync(join(dir, stale), "");
		writeFileSync(join(dir, "notes.json"), "{}");
		for (const name of [entry ?? "", stale, "notes.json"]) utimesSync(join(dir, name), past, past);

		await fileCache(dir).set("new", "y");
		expect(existsSync(join(dir, entry ?? ""))).toBe(false);
		expect(existsSync(join(dir, stale))).toBe(false);
		expect(existsSync(join(dir, "notes.json"))).toBe(true);
		expect(await fileCache(dir).get("new")).toBe("y");
	});

	test("a write that cannot be done throws", async () => {
		const dir = directory();
		writeFileSync(dir, "a file, not a directory");
		await expect(fileCache(dir).set("a", "x")).rejects.toThrow();
	});
});
