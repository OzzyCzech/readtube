# AI agents

[ReadTube](../README.md) › AI agents

Markdown gives an agent the transcript plus the context to cite it:

```bash
readtube "URL" --md | claude -p "Summarize this video in five bullet points"
readtube "URL" --md --timestamps | claude -p "Where does the speaker talk about pricing? Cite timestamps."
```

## Claude Code plugin

This repository is also a [Claude Code](https://claude.com/product/claude-code) plugin. Its `readtube` skill lets Claude
read YouTube videos: share a link, ask a question, and Claude fetches the transcript itself and answers from it. The
skill runs the installed `readtube` command; the plugin does not bring it along. When the command is missing, Claude
tells you how to install it instead of falling back to other tools.

**Install** – first ReadTube itself ([installation](../README.md#-installation)):

```bash
brew install ozzyczech/tap/readtube
```

Then the plugin – type in Claude Code:

```text
/plugin marketplace add OzzyCzech/readtube
/plugin install readtube@readtube
```

Claude Code 2.1.275 or later does both in one step: `/plugin install readtube --marketplace OzzyCzech/readtube`. Then
start a new session.

**Use** – paste a YouTube link and say what you want:

```text
Summarize https://youtu.be/jNQXAC9IVRw in five bullet points.
Where does the speaker in https://www.youtube.com/watch?v=VIDEO_ID talk about pricing? Cite timestamps.
Save the Czech subtitles of https://youtu.be/VIDEO_ID as subtitles.srt.
Which caption languages does https://youtu.be/VIDEO_ID have?
Compare what these two videos say about pricing: https://youtu.be/VIDEO_1 https://youtu.be/VIDEO_2
```

To call the skill explicitly, use `/readtube:readtube <url-or-id> [what to do]`, for example
`/readtube:readtube https://youtu.be/jNQXAC9IVRw summarize in one sentence`.

Claude picks the output for the task (Markdown, timestamped links for citations, SRT or WebVTT files), answers only
from the captions, and tells you when a video has none. The skill allows the `readtube` command, so Claude does not
ask for permission before each run.

**Update or remove** – in a terminal:

```bash
claude plugin update readtube@readtube     # the skill; takes effect after a restart
brew upgrade readtube                      # the CLI
claude plugin uninstall readtube@readtube
```

The skill does not pin a CLI version. If Claude reports an unknown option that the skill describes, the installed
ReadTube is older than the skill: run `brew upgrade readtube`.

**Without the plugin** – install ReadTube, copy [`skills/readtube`](../skills/readtube) to `~/.claude/skills/`, and
Claude Code loads it as `/readtube`. Other agents that support skills in the `SKILL.md` format can use the same folder.

**Coming from Captio** – remove the old plugin and its marketplace first:

```bash
claude plugin uninstall captio@captio
claude plugin marketplace remove captio
```

## Other agents

Agents with shell access can call the CLI directly; exit codes and `[ERROR_CODE]` messages on stderr make failures
easy to handle. [`llms-install.md`](../llms-install.md) tells an agent how to install and use ReadTube.

In your own agent or tool server, run `readtube` as a subprocess: standard output is the transcript (`--md` for the
model, `--json` for structured data), and a non-zero exit code with the `[ERROR_CODE]` that ends the error message
on stderr tells what went wrong ([CLI › Error codes](cli.md#error-codes)). Pass the URL as its own argument rather
than through a shell, and keep the cache on: asking about the same video again then sends no requests to YouTube.
