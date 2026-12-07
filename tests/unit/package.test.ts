import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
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
		const runs = [...skill.matchAll(new RegExp(`${pkg.name}@([\\w.-]+)`, "g"))].map(
			(match) => match[1],
		);
		expect(runs).toEqual([pkg.version, pkg.version]);
		expect(skill).toContain(`allowed-tools: Bash(npx -y ${pkg.name}@${pkg.version}:*)`);
		const guide = readFileSync(join(root, "llms-install.md"), "utf8");
		const pins = [...guide.matchAll(new RegExp(`${pkg.name}@(\\d[\\w.-]*)`, "g"))].map(
			(match) => match[1],
		);
		expect(pins).toEqual([pkg.version]);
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
		for (const file of ["cli/index.ts", "cli/run.ts"]) {
			const source = readFileSync(join(root, "src", file), "utf8");
			const imports = [...source.matchAll(/from "(\.[^"]+)"/g)].map((match) => match[1]);
			expect(imports.every((path) => path === "../index.js" || path === "./run.js")).toBe(true);
		}
	});
});
