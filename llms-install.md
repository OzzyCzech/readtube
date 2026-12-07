# Installing ReadTube (for AI agents)

ReadTube fetches the **existing captions** of a YouTube video (manual or automatically generated) and prints them as
text, Markdown, JSON, SRT or WebVTT. Use it when the user shares a YouTube link and the answer depends on what is said
in the video. It needs no account and no API key. It does not transcribe audio: a video without captions has no
transcript.

## Install

Pick one:

- **Node.js 22 or later:** `npm install --global readtube`, then run `readtube`.
- **macOS or Linux without Node.js:** `brew install ozzyczech/tap/readtube`.
- **Without installing:** `npx -y readtube@0.3.0 "<url-or-id>"`. Keep the exact version: npx can keep running a cached
  older version for a tag such as `@latest`.
- **Claude Code:** install the plugin, which includes a skill that runs ReadTube for you:
  `/plugin marketplace add OzzyCzech/readtube`, then `/plugin install readtube@readtube`.

Check the installation with `readtube --version`.

## Use

```bash
readtube "<url-or-id>" --format markdown               # summarize, answer questions, take notes
readtube "<url-or-id>" --format markdown --timestamps  # quotes with links to the moment
readtube "<url-or-id>" --format srt --output video.srt # subtitle file (or --format vtt)
readtube "<url-or-id>" --list                          # which caption languages exist
readtube "<url-or-id>" --lang cs,en                    # preferred languages, in order
```

Quote the URL. Run the command on its own, without pipes or `; echo $?`: the exit code tells what happened (2 invalid
link, 3 video, captions or language not available, 4 blocked by YouTube, 5 network error, 6 YouTube's API changed).
Errors go to stderr as `readtube: <message> [CODE]`.

## Rules

The full instructions for agents, including how to pick the output, handle languages and react to each exit code, are
in [`skills/readtube/SKILL.md`](skills/readtube/SKILL.md). Agents that support skills in the `SKILL.md` format can use
that folder as a skill. The most important rules:

- Answer only from the transcript, and keep the video's title and link so the user can check the source.
- Automatic captions contain recognition errors; say so when you quote them.
- To get the content in another language, fetch the original and translate it yourself. Do not use `--translate`.
- If the video has no captions, tell the user. ReadTube cannot transcribe audio.
