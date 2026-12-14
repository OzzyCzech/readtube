#!/usr/bin/env node
/**
 * CLI entry point: wires the process (arguments, streams, signals, files) to `run()`.
 * All runtime-specific code lives here; it uses Node.js APIs that Bun and Deno also provide.
 */
import { mkdir, stat, writeFile } from "node:fs/promises";
import http from "node:http";
import { homedir } from "node:os";
import { isAbsolute } from "node:path";
import process from "node:process";
import { cacheDirectory, fileCache } from "./cache.js";
import { type Cache, EXIT, run } from "./run.js";

// Node.js's fetch ignores HTTP_PROXY and HTTPS_PROXY unless told otherwise (Bun and Deno honor them),
// so behind a proxy, such as Claude Code's sandbox, every request would fail. Node.js versions
// without setGlobalProxyFromEnv need NODE_USE_ENV_PROXY=1 instead.
if (["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"].some((name) => process.env[name])) {
	http.setGlobalProxyFromEnv?.();
}

const controller = new AbortController();
process.once("SIGINT", () => {
	controller.abort(new Error("Interrupted"));
	process.once("SIGINT", () => process.exit(EXIT.ABORTED));
});

// Downstream commands like `head` may close the pipe early; that is not an error.
process.stdout.on("error", (error: NodeJS.ErrnoException) => {
	if (error.code === "EPIPE") process.exit(EXIT.OK);
	throw error;
});

const exitCode = await run(process.argv.slice(2), {
	stdout: (text) =>
		new Promise<void>((resolve, reject) => {
			process.stdout.write(text, (error) => (error ? reject(error) : resolve()));
		}),
	stderr: (text) => {
		process.stderr.write(text);
	},
	readStdin: process.stdin.isTTY ? undefined : readStdin,
	writeFile: (path, content) => writeFile(path, content, "utf8"),
	isDirectory: async (path) => (await stat(path)).isDirectory(),
	makeDirectory: async (path) => {
		await mkdir(path, { recursive: true });
	},
	signal: controller.signal,
	cache: openCache(),
});
process.exitCode = exitCode;

async function readStdin(): Promise<string> {
	const chunks: Buffer[] = [];
	for await (const chunk of process.stdin) chunks.push(Buffer.from(chunk));
	return Buffer.concat(chunks).toString("utf8");
}

/**
 * The on-disk cache, unless READTUBE_NO_CACHE is set. Without a home directory, the default location
 * would be relative to the working directory, so there is no cache then.
 */
function openCache(): Cache | undefined {
	if (process.env.READTUBE_NO_CACHE) return undefined;
	try {
		const directory = cacheDirectory(process.env, process.platform, homedir());
		if (!isAbsolute(directory) && !process.env.READTUBE_CACHE_DIR) return undefined;
		return fileCache(directory);
	} catch {
		return undefined;
	}
}
