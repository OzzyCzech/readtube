# Contributing

Requires [Rust](https://www.rust-lang.org/tools/install) (stable, 1.88 or later). [AGENTS.md](AGENTS.md) describes the
architecture, constraints and conventions; read it before changing code.

```bash
cargo build                                  # debug build → target/debug/readtube
cargo run -- "URL"                           # run the CLI from source
cargo test                                   # unit, golden, CLI, process and repository tests (no network)
cargo fmt                                    # rustfmt (CI runs cargo fmt --check)
cargo clippy --all-targets -- -D warnings    # lints
READTUBE_LIVE=1 cargo test --test live       # live tests against YouTube (manual only, a few requests)
cargo build --release                        # optimized, stripped binary → target/release/readtube
```

Tests run the CLI against a simulated YouTube (`tests/common`) and sanitized fixtures in `tests/fixtures`; they never
touch the network. `tests/golden` holds 244 CLI scenarios and function cases recorded from ReadTube 0.6.0; the output
must match them byte for byte.

The evals of the Claude Code skill (manual only, live YouTube, costs API usage) run whatever `readtube` is first on the
`PATH`, so put the local build first:

```bash
cargo build --release
PATH="$PWD/target/release:$PATH" claude plugin eval . --no-publish \
  --allow-tools 'Bash(readtube:*)' 'WebFetch(domain:www.youtube.com)'
```

Add `--case <name> --runs 1` to try one case first.

## Releasing

```bash
scripts/version.sh minor   # or patch, major, x.y.z: bumps the version everywhere, commits, tags
git push --follow-tags     # the publish workflow tests, builds the binaries and creates a GitHub Release
```

Before `scripts/version.sh`, give the new version its section in `CHANGELOG.md`: the GitHub Release shows that
section, and the script and the workflow stop without it. The script also needs a clean working tree; it sets the
version in `Cargo.toml`, `Cargo.lock` and `.claude-plugin/plugin.json`, commits it as `x.y.z` and tags `vx.y.z`.

The release has an archive per platform with a single `readtube` binary at its root (`readtube-<target>.tar.gz`, on
Windows `.zip`), plus `SHA256SUMS`. The workflow then renders the Homebrew formula from them
(`scripts/homebrew-formula.sh`) and pushes it to the tap
[OzzyCzech/homebrew-tap](https://github.com/OzzyCzech/homebrew-tap). That needs a deploy key with write access on the
tap whose private key is the `HOMEBREW_TAP_DEPLOY_KEY` secret of this repository; without the secret, the step only
warns.

The Claude Code plugin needs no separate publishing: Claude Code installs it straight from this repository's default
branch. People who already have it installed get skill changes only when the version in `.claude-plugin/plugin.json`
changes, which `scripts/version.sh` does.
