import { createHash, randomUUID } from "node:crypto";
import { mkdir, readdir, readFile, rename, stat, unlink, writeFile } from "node:fs/promises";
import { join } from "node:path";
import type { Cache } from "./run.js";

/** How long a cached result is used: 3 days. */
export const CACHE_TTL = 3 * 24 * 60 * 60 * 1000;

/** Entries are named by the SHA-256 of their key; pruning never touches other files. */
const ENTRY = /^[0-9a-f]{64}\.json(?:\.[0-9a-f-]+\.tmp)?$/;

/**
 * The cache directory: `READTUBE_CACHE_DIR`, else `$XDG_CACHE_HOME/readtube`, else the platform's
 * cache location (`~/Library/Caches/readtube` on macOS, `%LOCALAPPDATA%\readtube\Cache` on Windows,
 * `~/.cache/readtube` elsewhere).
 */
export function cacheDirectory(
	env: Record<string, string | undefined>,
	platform: string,
	home: string,
): string {
	if (env.READTUBE_CACHE_DIR) return env.READTUBE_CACHE_DIR;
	if (env.XDG_CACHE_HOME) return join(env.XDG_CACHE_HOME, "readtube");
	if (platform === "darwin") return join(home, "Library", "Caches", "readtube");
	if (platform === "win32") {
		return join(env.LOCALAPPDATA || join(home, "AppData", "Local"), "readtube", "Cache");
	}
	return join(home, ".cache", "readtube");
}

/**
 * A cache of one file per entry. An entry older than `ttl` is a miss; expired entries are removed
 * on the first write. Writes go to a temporary file first, so a reader never sees half an entry.
 */
export function fileCache(directory: string, ttl = CACHE_TTL, now = Date.now): Cache {
	const path = (key: string) =>
		join(directory, `${createHash("sha256").update(key).digest("hex")}.json`);
	let pruned = false;
	return {
		async get(key) {
			const file = path(key);
			try {
				if (now() - (await stat(file)).mtimeMs > ttl) return undefined;
				return await readFile(file, "utf8");
			} catch (error) {
				if ((error as NodeJS.ErrnoException).code === "ENOENT") return undefined;
				throw error;
			}
		},
		async set(key, value) {
			await mkdir(directory, { recursive: true });
			const file = path(key);
			const temporary = `${file}.${randomUUID()}.tmp`;
			try {
				await writeFile(temporary, value, "utf8");
				await rename(temporary, file);
			} finally {
				await unlink(temporary).catch(() => {});
			}
			if (!pruned) {
				pruned = true;
				await prune(directory, ttl, now);
			}
		},
	};
}

async function prune(directory: string, ttl: number, now: () => number): Promise<void> {
	for (const name of await readdir(directory)) {
		if (!ENTRY.test(name)) continue;
		const file = join(directory, name);
		const modified = await stat(file).then(
			(info) => info.mtimeMs,
			() => undefined,
		);
		if (modified !== undefined && now() - modified > ttl) await unlink(file).catch(() => {});
	}
}
