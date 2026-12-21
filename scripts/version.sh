#!/bin/sh
# Sets the version of a release everywhere it is written, then commits and tags it:
#
#   scripts/version.sh <patch|minor|major|x.y.z>
#   git push --follow-tags
#
# The version lives in Cargo.toml (and Cargo.lock) and in the Claude Code plugin manifest, which
# Claude Code uses to tell installed plugins that the skill changed. CHANGELOG.md needs a section for
# the new version first: the GitHub Release shows it, and the publish workflow stops without it.
set -eu
cd "$(dirname "$0")/.."

if [ $# -ne 1 ]; then
	echo "Usage: scripts/version.sh <patch|minor|major|x.y.z>" >&2
	exit 2
fi
if [ -n "$(git status --porcelain)" ]; then
	echo "The working tree has changes; commit or stash them first." >&2
	exit 1
fi

current=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
major=${current%%.*}
rest=${current#*.}
minor=${rest%%.*}
patch=${rest#*.}
case $1 in
	patch) new="$major.$minor.$((patch + 1))" ;;
	minor) new="$major.$((minor + 1)).0" ;;
	major) new="$((major + 1)).0.0" ;;
	*) new=$1 ;;
esac
if ! expr "x$new" : 'x[0-9][0-9]*\.[0-9][0-9]*\.[0-9][0-9]*$' > /dev/null; then
	echo "Invalid version \"$new\"" >&2
	exit 2
fi
if git rev-parse -q --verify "refs/tags/v$new" > /dev/null; then
	echo "Tag v$new already exists." >&2
	exit 1
fi
if ! grep -q "^## \[$new\]" CHANGELOG.md; then
	echo "CHANGELOG.md has no section for $new." >&2
	exit 1
fi

# Only the first version line of each file: the package's in Cargo.toml, the plugin's in plugin.json.
replace_first() {
	awk -v pattern="$2" -v line="$3" '!done && $0 ~ pattern { print line; done = 1; next } { print }' "$1" > "$1.tmp"
	mv "$1.tmp" "$1"
}
replace_first Cargo.toml '^version = "' "version = \"$new\""
replace_first .claude-plugin/plugin.json '^[[:space:]]*"version": "' "	\"version\": \"$new\","
cargo update --workspace --quiet

git add Cargo.toml Cargo.lock .claude-plugin/plugin.json
git commit --quiet -m "$new"
git tag -a "v$new" -m "$new"
echo "$current → $new; push with: git push --follow-tags"
