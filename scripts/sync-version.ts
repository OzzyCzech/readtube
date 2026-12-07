/**
 * Writes the version from package.json into src/version.ts, the Claude Code plugin manifest and the npx command
 * of the skill.
 * Runs automatically from the npm `version` lifecycle script (`npm version patch`).
 */
import { readFileSync, writeFileSync } from "node:fs";

const root = new URL("../", import.meta.url);
const { name, version } = JSON.parse(readFileSync(new URL("package.json", root), "utf8"));

writeFileSync(
	new URL("src/version.ts", root),
	`/** ReadTube version. Kept in sync with package.json by \`scripts/sync-version.ts\`. */\nexport const VERSION = "${version}";\n`,
);
console.log(`src/version.ts → ${version}`);

// Replace only the version string to keep the manifest's formatting.
const plugin = new URL(".claude-plugin/plugin.json", root);
const manifest = readFileSync(plugin, "utf8");
const updated = manifest.replace(/("version":\s*")[^"]*"/, `$1${version}"`);
if (updated === manifest && JSON.parse(manifest).version !== version) {
	throw new Error(".claude-plugin/plugin.json has no version field");
}
writeFileSync(plugin, updated);
console.log(`.claude-plugin/plugin.json → ${version}`);

// The skill runs this exact version: npx caches a tag such as @latest as a semver range of the version it first
// installed, so after a minor release it kept running the old CLI.
const skill = new URL("skills/readtube/SKILL.md", root);
const instructions = readFileSync(skill, "utf8");
const spec = new RegExp(`(${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}@)[\\w.-]+`, "g");
if (instructions.match(spec) === null)
	throw new Error(`skills/readtube/SKILL.md never runs ${name}@<version>`);
writeFileSync(skill, instructions.replace(spec, `$1${version}`));
console.log(`skills/readtube/SKILL.md → ${name}@${version}`);
