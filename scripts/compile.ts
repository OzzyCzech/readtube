/**
 * Compiles standalone CLI executables for every supported platform into dist/bin/.
 *
 *   bun scripts/compile.ts                 # all targets
 *   bun scripts/compile.ts linux-x64       # selected targets
 *
 * Builds are reproducible as far as Bun allows: the Bun version is pinned in
 * package.json ("packageManager") and the flags below are fixed.
 */
import { mkdirSync } from "node:fs";

export const TARGETS = [
	"darwin-arm64",
	"darwin-x64",
	"linux-arm64",
	"linux-x64",
	"windows-x64",
] as const;

const requested = process.argv.slice(2);
const unknown = requested.filter((target) => !(TARGETS as readonly string[]).includes(target));
if (unknown.length > 0) {
	console.error(`Unknown target(s): ${unknown.join(", ")}. Supported: ${TARGETS.join(", ")}`);
	process.exit(2);
}

mkdirSync("dist/bin", { recursive: true });
for (const target of requested.length > 0 ? requested : TARGETS) {
	const outfile = `dist/bin/readtube-${target}${target.startsWith("windows") ? ".exe" : ""}`;
	const result = Bun.spawnSync(
		[
			"bun",
			"build",
			"./src/cli/index.ts",
			"--compile",
			"--minify",
			`--target=bun-${target}`,
			`--outfile=${outfile}`,
		],
		{ stdout: "inherit", stderr: "inherit" },
	);
	if (result.exitCode !== 0) process.exit(result.exitCode ?? 1);
	console.log(`✓ ${outfile}`);
}
