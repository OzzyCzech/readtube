/**
 * Files that pin the exact CLI version, and the pattern that finds the pin. Shared by scripts/sync-version.ts and the
 * package test.
 *
 * The skill and the docs run `npx -y readtube@<version>`, never a tag: npx caches a tag such as @latest as a semver
 * range of the version it first installed, so after a minor release it kept running the old CLI.
 */

/** Files with a pinned npx command. Each must contain at least one pin. */
export const PINNED_FILES = ["skills/readtube/SKILL.md", "llms-install.md", "README.md"] as const;

/**
 * Matches `<name>@<version>`, including a pre-release such as `1.0.0-rc-1` or `1.0.0-rc.1`, and captures the version
 * as group 2. Only versions match, so the plugin id `readtube@readtube` stays, and a sentence period after a version
 * is not part of it.
 */
export function pinPattern(name: string): RegExp {
	const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
	return new RegExp(
		`(${escaped}@)(\\d+\\.\\d+\\.\\d+(?:-[0-9A-Za-z-]+(?:\\.[0-9A-Za-z-]+)*)?)`,
		"g",
	);
}
