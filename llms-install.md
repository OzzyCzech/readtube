# Installing ReadTube (for AI agents)

ReadTube fetches the **existing captions** of a YouTube video (manual or automatically generated) and prints them as
text, Markdown, JSON, SRT or WebVTT. Use it when the user shares a YouTube link and the answer depends on what is said
in the video. It needs no account and no API key. It does not transcribe audio: a video without captions has no
transcript.

## Install

Pick one:

- **Node.js 22 or later:** `npm install --global readtube`. This puts the `readtube` command on the PATH.
- **macOS or Linux without Node.js:** `brew install ozzyczech/tap/readtube`. This also puts `readtube` on the PATH.
- **Windows without Node.js:** download `readtube-windows-x64.zip` from the
  [latest GitHub Release](https://github.com/OzzyCzech/readtube/releases/latest) and run `readtube.exe` from it.
- **Without installing (Node.js 22 or later):** run `npx -y readtube@0.5.1` in place of `readtube` in every command
  below. Keep the exact version: npx can keep running a cached older version for a tag such as `@latest`.
- **Claude Code:** install the plugin, which includes a skill that runs ReadTube through npx (Node.js 22 or later):
  `claude plugin marketplace add OzzyCzech/readtube`, then `claude plugin install readtube@readtube`. The skill is
  available in the next session.

Check the installation with `readtube --version` (or `npx -y readtube@0.5.1 --version`).

## Use

```bash
readtube "<url-or-id>" --md                   # summarize, answer questions, take notes
readtube "<url-or-id>" --md --timestamps      # quotes with links to the moment
readtube "<url-or-id>" --output video.srt     # subtitle file (or video.vtt)
readtube "<url-or-id>" --md --output <dir>/   # file named after the video's title; prints its path
readtube "<url-or-id>" --list                 # which caption languages exist
readtube "<url-or-id>" --lang cs,en           # preferred languages, in order
readtube "<url-1>" "<url-2>" --md             # several videos in one command
```

Results are cached for 3 days, so running the command again for the same video sends no requests to YouTube
(`--no-cache` fetches again). With several videos, a failed one is reported on stderr with its ID, the others are
still printed, and the exit code is that of the first failure.

Quote the URL. Run the command on its own, without pipes or `; echo $?`, and react to the exit code:

| Exit code | Meaning                                                                               |
| --------- | ------------------------------------------------------------------------------------- |
| 0         | Success                                                                               |
| 1         | Unexpected error                                                                      |
| 2         | Not a YouTube URL or video ID, or a wrong command (unknown option, invalid value)     |
| 3         | Video, captions or language not available                                             |
| 4         | Blocked by YouTube (bot check, rate limit, PO token, consent); do not retry in a loop |
| 5         | Network error or timeout; retry once                                                  |
| 6         | Unexpected response from YouTube; a newer ReadTube version may be needed              |
| 130       | Interrupted                                                                           |

Errors go to stderr as `readtube: <message>`. Errors about the video or YouTube end with a code such as
`[LANGUAGE_NOT_AVAILABLE]`; usage errors suggest `readtube --help` instead.

## Rules

The full instructions for agents, including how to pick the output, handle languages and react to each error, are in
[`skills/readtube/SKILL.md`](skills/readtube/SKILL.md). Agents that support skills in the `SKILL.md` format can use
that folder as a skill. The most important rules:

- Answer only from the transcript, and keep the video's title and link so the user can check the source.
- Automatic captions contain recognition errors; say so when you quote them.
- To get the content in another language, fetch the original and translate it yourself. ReadTube does not translate.
- If the video has no captions, tell the user. ReadTube cannot transcribe audio.
