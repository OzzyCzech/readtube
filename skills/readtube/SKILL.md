---
name: readtube
description: >-
  Get what a YouTube video says from its existing captions: summarize it, answer questions about it, quote it with
  timestamps, take notes, or save its transcript or subtitles (SRT, WebVTT). Use this skill whenever the user shares a
  YouTube link (youtube.com, youtu.be, shorts) or video ID and the answer depends on what is said in the video, or asks
  for a transcript, subtitles or caption languages. Prefer it over yt-dlp, fetching the watch page or guessing from
  the title. It does not transcribe audio: a video without captions has no transcript.
argument-hint: "<youtube-url-or-id> [what to do with it]"
allowed-tools: Bash(npx -y readtube@0.3.2:*)
---

# ReadTube: YouTube transcripts

Arguments (empty when the skill was triggered by a YouTube link in the conversation): $ARGUMENTS

Run the ReadTube CLI through npx with exactly this version, the one these instructions describe (updating the plugin
updates it):

```bash
npx -y readtube@0.3.2 "<url-or-id>" --format markdown
```

Quote the URL. Video IDs (11 characters) work too. Run the command on its own, without `; echo $?`, pipes or
redirects: the Bash tool already reports a non-zero exit code, and a longer command needs the user's permission.

## Pick the output

| Goal                                       | Flags                                                    |
| ------------------------------------------ | -------------------------------------------------------- |
| Summary, questions, notes                  | `--format markdown`                                      |
| Quotes or "where does it say…" (citations) | `--format markdown --timestamps`                         |
| Structured data                            | `--format json`                                          |
| Subtitle file                              | `--format srt` or `--format vtt`, plus `--output <file>` |
| Which languages exist                      | `--list`                                                 |
| Title, channel, duration only              | `--metadata`                                             |

Markdown starts with the title, link, author, duration, language and whether the captions are manually created or
automatically generated. With `--timestamps`, every line is `- [mm:ss](link to that moment) text`; reuse those
links when citing.

When the video has chapters in its description, the Markdown transcript is split under `### [mm:ss](link) Title`
headings. Follow those chapters when summarizing or taking notes, and use them to find the part the user asks about.

For very long videos (well over an hour), save with `--output <file>.md` and search or read the file in parts
instead of loading everything at once; the chapter headings show where each part starts.

Results are cached for 3 days, so running the command again for the same video (for example with `--timestamps`)
is instant and sends no requests to YouTube. Use `--no-cache` only when the user says the captions have changed.

## Several videos

Pass all of them to one command instead of running it once per video:

```bash
npx -y readtube@0.3.2 "<url-1>" "<url-2>" --format markdown
```

Each video starts with its own title header, and videos are separated by `---` (JSON is an array; SRT and WebVTT
take one video at a time). When some videos fail, the others are still printed, each error line names its video
(`readtube: VIDEO_ID: <message> [CODE]`), and the exit code is that of the first failure. Report the failed videos
to the user and work with the rest.

## Languages

- Without `--lang`, ReadTube returns the video's original language, preferring manual captions.
- `--lang cs,en` tries Czech first, then English. `--generated-only` limits it to automatic captions.
- If the user wants the content in a language the video has no captions in, fetch the original and translate it
  yourself, and say that the translation is yours. Do not use `--translate`: YouTube currently refuses machine
  translations (`TRANSLATION_NOT_AVAILABLE`).

## Errors

Errors go to stderr as `readtube: <message>`; errors about the video or YouTube end with a `[CODE]`. React to the
exit code:

- **1** Unexpected error: tell the user.
- **2** Not a YouTube video URL or ID: ask the user for a valid link. A wrong command (unknown option, invalid value)
  also exits with 2 and suggests `readtube --help`: fix the command.
- **3** Video, captions or language not available: tell the user. For `LANGUAGE_NOT_AVAILABLE`, offer the languages
  from the message. For `TRANSCRIPTS_DISABLED`, explain that ReadTube cannot transcribe audio.
- **4** Blocked by YouTube (bot check, rate limit, PO token, consent): tell the user. Do not retry in a loop; it
  usually needs time or another network.
- **5** Network error or timeout: retry once.
- **6** YouTube's API changed: tell the user; a newer version of the ReadTube plugin may be needed.

## Faithfulness

- The transcript is your only source for what the video says. Do not add content from memory.
- Automatic captions have recognition errors and little punctuation. Mention that when quoting them, and fix only
  obvious punctuation, never wording, in quotes.
- When you summarize, keep the video's title and link so the user can check the source.
