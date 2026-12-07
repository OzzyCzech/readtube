import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { PINNED_FILES, pinPattern } from "../../scripts/version-pin.js";
import * as readtube from "../../src/index.js";

const root = fileURLToPath(new URL("../../", import.meta.url));
const pkg = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));

describe("package", () => {
	test("VERSION matches package.json", () => {
		expect(readtube.VERSION).toBe(pkg.version);
	});

	test("Claude Code plugin matches package.json", () => {
		const plugin = JSON.parse(readFileSync(join(root, ".claude-plugin/plugin.json"), "utf8"));
		const marketplace = JSON.parse(
			readFileSync(join(root, ".claude-plugin/marketplace.json"), "utf8"),
		);
		expect(plugin.version).toBe(pkg.version);
		expect(existsSync(join(root, plugin.icon))).toBe(true);
		expect(marketplace.plugins.map((entry: { name: string }) => entry.name)).toEqual([plugin.name]);
		const skill = readFileSync(join(root, "skills/readtube/SKILL.md"), "utf8");
		expect(skill).toStartWith("---\nname: readtube\n");
		expect(skill).toContain(`allowed-tools: Bash(npx -y ${pkg.name}@${pkg.version}:*)`);
		for (const file of PINNED_FILES) {
			const text = readFileSync(join(root, file), "utf8");
			const pins = new Set([...text.matchAll(pinPattern(pkg.name))].map((match) => match[2]));
			expect({ file, pins: [...pins] }).toEqual({ file, pins: [pkg.version] });
			expect(text).not.toContain(`${pkg.name}@latest`);
		}
	});

	test("pinPattern matches whole versions only", () => {
		const pin = (text: string) => text.replace(pinPattern("readtube"), "$1X");
		expect(pin("npx -y readtube@0.4.1-rc-1 URL")).toBe("npx -y readtube@X URL");
		expect(pin("Bash(npx -y readtube@1.0.0-rc.1:*)")).toBe("Bash(npx -y readtube@X:*)");
		expect(pin("Run readtube@0.3.0.")).toBe("Run readtube@X.");
		expect(pin("claude plugin install readtube@readtube")).toBe(
			"claude plugin install readtube@readtube",
		);
	});

	test("exports the documented API", () => {
		expect(Object.keys(readtube).sort()).toEqual([
			"ReadTubeError",
			"TRANSCRIPT_FORMATS",
			"VERSION",
			"formatTranscript",
			"getText",
			"getTranscript",
			"getVideoMetadata",
			"isReadTubeError",
			"listTranscripts",
			"parseVideoId",
		]);
	});

	test("has no runtime dependencies", () => {
		expect(pkg.dependencies ?? {}).toEqual({});
	});

	test("the core library uses no runtime-specific APIs", () => {
		const files = readdirSync(join(root, "src"), { recursive: true, encoding: "utf8" }).filter(
			(file) => file.endsWith(".ts") && !file.startsWith("cli"),
		);
		expect(files.length).toBeGreaterThan(10);
		for (const file of files) {
			const source = readFileSync(join(root, "src", file), "utf8");
			expect({
				file,
				match: source.match(/from "node:|\bBun\.|\bDeno\.|\bprocess\.|\brequire\(/)?.[0],
			}).toEqual({
				file,
				match: undefined,
			});
		}
	});

	test("the CLI only uses the public API", () => {
		const allowed = ["../index.js", "./run.js", "./cache.js"];
		for (const file of ["cli/index.ts", "cli/run.ts", "cli/cache.ts"]) {
			const source = readFileSync(join(root, "src", file), "utf8");
			const imports = [...source.matchAll(/from "(\.[^"]+)"/g)].map((match) => match[1]);
			expect({ file, imports: imports.filter((path) => !allowed.includes(path ?? "")) }).toEqual({
				file,
				imports: [],
			});
		}
	});
});
