/**
 * Packs the library like `npm publish` would, installs the tarball into a temporary
 * project and runs tests/smoke/smoke.mjs under Node.js, Bun and Deno, plus the `readtube` bin.
 *
 *   bun scripts/smoke.ts
 *
 * Runtimes that are not installed are skipped unless CI is set.
 */
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { type AddressInfo, createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const { version } = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
const dir = mkdtempSync(join(tmpdir(), "readtube-smoke-"));
const PROXY_SUPPORT =
	"process.exit(typeof require('node:http').setGlobalProxyFromEnv === 'function' ? 0 : 1)";

interface Packed {
	filename: string;
	size: number;
	files: { path: string }[];
}

function run(cmd: string[], cwd = root): string {
	const result = Bun.spawnSync(cmd, { cwd, stdout: "pipe", stderr: "pipe" });
	if (result.exitCode !== 0) {
		console.error(result.stdout.toString(), result.stderr.toString());
		throw new Error(`Command failed (${result.exitCode}): ${cmd.join(" ")}`);
	}
	return result.stdout.toString();
}

try {
	run(["bun", "run", "build"]);
	// Older npm versions print an array; npm 12 prints an object keyed by package name.
	const output = JSON.parse(
		run(["npm", "pack", "--json", "--ignore-scripts", "--pack-destination", dir]),
	);
	const packed: Packed = Array.isArray(output) ? output[0] : Object.values(output)[0];
	const files = packed.files.map((file) => file.path);
	if (
		!files.includes("dist/index.js") ||
		!files.includes("dist/index.d.ts") ||
		!files.includes("dist/cli/index.js")
	) {
		throw new Error(`Package is missing build output: ${files.join(", ")}`);
	}
	if (
		files.some(
			(file) =>
				file.startsWith("src/") || file.startsWith("tests/") || file.startsWith("dist/bin/"),
		)
	) {
		throw new Error(`Package contains files it should not: ${files.join(", ")}`);
	}
	console.log(`✓ packed ${packed.filename} (${files.length} files, ${packed.size} bytes)`);

	writeFileSync(
		join(dir, "package.json"),
		JSON.stringify({ name: "readtube-smoke", private: true, type: "module" }),
	);
	run(
		["npm", "install", "--no-audit", "--no-fund", "--ignore-scripts", `./${packed.filename}`],
		dir,
	);
	copyFileSync(join(root, "tests/smoke/smoke.mjs"), join(dir, "smoke.mjs"));

	const runtimes: [string, string[]][] = [
		["node", ["node", "smoke.mjs"]],
		["bun", ["bun", "smoke.mjs"]],
		["deno", ["deno", "run", "--quiet", "smoke.mjs"]],
	];
	for (const [name, cmd] of runtimes) {
		if (Bun.which(name) === null) {
			if (process.env.CI) throw new Error(`${name} is not installed`);
			console.log(`- ${name}: not installed, skipped`);
			continue;
		}
		process.stdout.write(run(cmd, dir));
	}

	const bin = join(
		dir,
		"node_modules",
		".bin",
		process.platform === "win32" ? "readtube.cmd" : "readtube",
	);
	const printed = run([bin, "--version"], dir).trim();
	if (printed !== version)
		throw new Error(`readtube --version printed "${printed}", expected "${version}"`);
	console.log(`✓ bin: readtube --version → ${printed}`);

	if (Bun.spawnSync(["node", "-e", PROXY_SUPPORT]).exitCode === 0) {
		const seen = await requestsThroughProxy(bin);
		if (!seen.some((line) => line.startsWith("CONNECT www.youtube.com:443 "))) {
			throw new Error(
				`readtube ignored HTTPS_PROXY; the proxy saw: ${seen.join(", ") || "nothing"}`,
			);
		}
		console.log("✓ bin: requests go through HTTPS_PROXY");
	} else {
		console.log("- bin: proxy check skipped, this Node.js has no http.setGlobalProxyFromEnv");
	}
} finally {
	rmSync(dir, { recursive: true, force: true });
}

/**
 * Runs the bin behind a local proxy that refuses every request and returns the request lines it saw.
 * Nothing reaches YouTube.
 */
async function requestsThroughProxy(bin: string): Promise<string[]> {
	const seen: string[] = [];
	const proxy = createServer((socket) => {
		socket.once("data", (data) => {
			seen.push(data.toString().split("\r\n")[0] ?? "");
			socket.end("HTTP/1.1 403 Forbidden\r\n\r\n");
		});
	});
	await new Promise<void>((resolve) => proxy.listen(0, "127.0.0.1", resolve));
	const url = `http://127.0.0.1:${(proxy.address() as AddressInfo).port}`;
	const child = Bun.spawn([bin, "jNQXAC9IVRw", "--timeout", "10"], {
		cwd: dir,
		// Without READTUBE_NO_CACHE, a video fetched before comes from the cache and sends no request.
		env: {
			...process.env,
			HTTPS_PROXY: url,
			https_proxy: url,
			NO_PROXY: "",
			no_proxy: "",
			READTUBE_NO_CACHE: "1",
		},
		stdout: "ignore",
		stderr: "ignore",
	});
	await child.exited;
	proxy.close();
	return seen;
}
