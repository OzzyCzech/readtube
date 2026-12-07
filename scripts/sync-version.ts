/**
 * Writes the version from package.json into src/version.ts, the Claude Code plugin manifest and the pinned npx
 * commands (see scripts/version-pin.ts). Runs automatically from the npm `version` lifecycle script
 * (`npm version patch`). Every file is checked before any is written, so a failure leaves the tree unchanged.
 */
import { readFileSync, writeFileSync } from "node:fs";
import { PINNED_FILES, pinPattern } from "./version-pin.js";

const root = new URL("../", import.meta.url);
const read = (file: string) => readFileSync(new URL(file, root), "utf8");
const { name, version } = JSON.parse(read("package.json"));

const writes: [file: string, content: string][] = [
	[
		"src/version.ts",
		`/** ReadTube version. Kept in sync with package.json by \`scripts/sync-version.ts\`. */\nexport const VERSION = "${version}";\n`,
	],
];

// Replace only the version string to keep the manifest's formatting.
const manifest = read(".claude-plugin/plugin.json");
const updated = manifest.replace(/("version":\s*")[^"]*"/, `$1${version}"`);
if (updated === manifest && JSON.parse(manifest).version !== version) {
	throw new Error(".claude-plugin/plugin.json has no version field");
}
writes.push([".claude-plugin/plugin.json", updated]);

for (const file of PINNED_FILES) {
	const text = read(file);
	if (text.match(pinPattern(name)) === null)
		throw new Error(`${file} never runs ${name}@<version>`);
	writes.push([file, text.replace(pinPattern(name), `$1${version}`)]);
}

for (const [file, content] of writes) {
	writeFileSync(new URL(file, root), content);
	console.log(`${file} → ${version}`);
}
