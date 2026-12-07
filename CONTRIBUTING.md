# Contributing

Requires [Bun](https://bun.sh) (version pinned in `package.json`). [AGENTS.md](AGENTS.md) describes the architecture,
constraints and conventions; read it before changing code.

```bash
bun install            # also builds dist/
bun run dev -- "URL"   # run the CLI from source
bun run test           # typecheck + unit tests (no network)
bun run test:live      # live tests against YouTube (~25 requests; also weekly in CI)
bun run test:smoke     # pack, install and run under Node.js, Bun and Deno
bun run test:skill     # evals of the Claude Code skill (manual only, live YouTube, costs API usage)
bun run format         # Biome format + lint
bun run build          # ESM + declarations into dist/
bun run compile        # standalone executable for this machine: dist/bin/readtube
bun run compile:all    # executables for macOS, Linux and Windows (x64/arm64)
```

Unit tests use mocked `fetch` responses and sanitized fixtures in `tests/fixtures`; they never touch the network.

## Releasing

```bash
npm version patch      # bumps the version everywhere (package.json, plugin, pinned npx commands), commits, tags
git push --follow-tags # the publish workflow tests, publishes to npm and creates a GitHub Release with binaries
```

Before `npm version`, give the new version its section in `CHANGELOG.md`: the GitHub Release shows that section, and
the workflow stops without it.

The release workflow publishes with npm provenance through
[trusted publishing](https://docs.npmjs.com/trusted-publishers) (OIDC), so no npm token is stored in the repository.
This needs a one-time setup on npm before the first tagged release:

```bash
npm trust github readtube --file publish.yml --repository OzzyCzech/readtube --allow-publish
```

(or _Settings → Trusted publishing_ on npmjs.com). For a package that has never been published, npm expects the first
publish within two days of creating the configuration; alternatively publish the first version manually with
`npm publish --access public` and configure trusted publishing afterwards.

The release archives contain a single `readtube` binary each, plus `SHA256SUMS`. The workflow then renders the Homebrew
formula from them (`scripts/homebrew-formula.ts`) and pushes it to the tap
[OzzyCzech/homebrew-tap](https://github.com/OzzyCzech/homebrew-tap). That needs a deploy key with write access on the
tap whose private key is the `HOMEBREW_TAP_DEPLOY_KEY` secret of this repository; without the secret, the step only
warns.

The Claude Code plugin needs no separate publishing: Claude Code installs it straight from this repository's default
branch. People who already have it installed get skill changes only when the version in `.claude-plugin/plugin.json`
changes, which `npm version` does.
