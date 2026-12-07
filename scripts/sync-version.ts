/**
 * Writes the version from package.json into src/version.ts, the Claude Code plugin manifest and the npx commands
 * of the skill and llms-install.md.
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

// The skill and the agent install guide run this exact version: npx caches a tag such as @latest as a semver range of
// the version it first installed, so after a minor release it kept running the old CLI. Only versions are replaced, so
// the plugin id readtube@readtube stays.
const spec = new RegExp(
	`(${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}@)\\d+\\.\\d+\\.\\d+(?:-[\\w.]+)?`,
	"g",
);
for (const file of ["skills/readtube/SKILL.md", "llms-install.md"]) {
	const url = new URL(file, root);
	const text = readFileSync(url, "utf8");
	if (text.match(spec) === null) throw new Error(`${file} never runs ${name}@<version>`);
	writeFileSync(url, text.replace(spec, `$1${version}`));
	console.log(`${file} → ${name}@${version}`);
}
