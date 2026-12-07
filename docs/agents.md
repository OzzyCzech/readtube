# AI agents

[ReadTube](../README.md) › AI agents

Markdown gives an agent the transcript plus the context to cite it:

```bash
readtube "URL" --format markdown | claude -p "Summarize this video in five bullet points"
readtube "URL" --format markdown --timestamps | claude -p "Where does the speaker talk about pricing? Cite timestamps."
```

## Claude Code plugin

This repository is also a [Claude Code](https://claude.com/product/claude-code) plugin. Its `readtube` skill lets Claude
read YouTube videos: share a link, ask a question, and Claude fetches the transcript itself and answers from it. The
skill runs `npx -y readtube@<version>` with the CLI version it was released with, so the only requirement is
Node.js 22 or later; you do not install ReadTube separately, and updating the plugin updates the CLI.

**Install** – type in Claude Code:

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
from the captions, and tells you when a video has none. The skill allows its own `npx` command, so Claude does not ask
for permission before each run.

**Update or remove** – in a terminal:

```bash
claude plugin update readtube@readtube     # takes effect after a restart
claude plugin uninstall readtube@readtube
```

**Without the plugin** – copy [`skills/readtube`](../skills/readtube) to `~/.claude/skills/` and Claude Code loads it
as `/readtube`. Other agents that support skills in the `SKILL.md` format can use the same folder.

**Coming from Captio** – remove the old plugin and its marketplace first:

```bash
claude plugin uninstall captio@captio
claude plugin marketplace remove captio
```

## Other agents

Agents with shell access can call the CLI directly; exit codes and `[ERROR_CODE]` messages on stderr make failures
easy to handle. [`llms-install.md`](../llms-install.md) tells an agent how to install and use ReadTube. In your own
agent or tool server, use the [library](library.md):

```typescript
import { formatTranscript, getTranscript, isReadTubeError } from "readtube";

export async function youtubeTranscriptTool({ url, language }: { url: string; language?: string }) {
	try {
		const transcript = await getTranscript(url, language ? { languages: [language] } : {});
		return formatTranscript(transcript, "markdown");
	} catch (error) {
		if (isReadTubeError(error)) return `Transcript unavailable (${error.code}): ${error.message}`;
		throw error;
	}
}
```
