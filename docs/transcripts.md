# Transcripts: formats, chapters and languages

[ReadTube](../README.md) › Transcripts

## Output formats

| Format            | Description                                                                                                                                          |
| ----------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| Text (default)    | Readable paragraphs without metadata. With `--timestamps`: one `[mm:ss] text` line per caption.                                                      |
| Markdown (`--md`) | Title, source, author, duration, language and caption type, then the transcript. With `--timestamps`: list items linking to the moment in the video. |
| JSON (`--json`)   | The complete transcript with the video details; see [JSON](#json).                                                                                   |
| SRT (`--srt`)     | SubRip subtitles. Overlapping automatic captions are cut at the next cue.                                                                            |
| WebVTT (`--vtt`)  | WebVTT subtitles with escaped cue text.                                                                                                              |

`--output` with a `.md`, `.json`, `.srt` or `.vtt` file name picks the format too.

```markdown
# Me at the zoo

- Source: https://www.youtube.com/watch?v=jNQXAC9IVRw
- Author: jawed
- Duration: 00:19
- Language: English (en)
- Transcript: Manually created

## Transcript

All right, so here we are, in front of the elephants the cool thing about these guys is…
```

Text is normalized but never rewritten or summarized. Paragraphs break on speaker changes (`>>`), pauses of two seconds
or more, and at sentence ends once a paragraph is long. A cue that repeats the previous text at the same start time
(an artifact of animated captions) is dropped; identical text at any other time is kept, because people do repeat
themselves and automatic captions overlap all the time.

## JSON

`--json` prints the transcript as one object (an array of them for several videos). All times are in seconds, with
millisecond precision. Fields YouTube does not report are left out, never guessed. Shortened:

```json
{
  "video": {
    "id": "jNQXAC9IVRw",
    "url": "https://www.youtube.com/watch?v=jNQXAC9IVRw",
    "title": "Me at the zoo",
    "author": "jawed",
    "channelId": "UC4QobU6STFB0P71PMvOGN5A",
    "duration": 19,
    "thumbnail": "https://i.ytimg.com/vi/jNQXAC9IVRw/hqdefault.jpg?…",
    "description": "…"
  },
  "language": "English",
  "languageCode": "en",
  "isGenerated": false,
  "isTranslated": false,
  "segments": [
    {
      "text": "All right, so here we are, in front of the elephants",
      "start": 1.2,
      "duration": 2.16
    }
  ]
}
```

- `video` – the video details, as `--metadata --json` prints them; `chapters` (each with `title` and `start`) when
  the description has [chapters](#chapters).
- `language`, `languageCode` – the language of the caption track.
- `isGenerated` – `true` for YouTube's automatic captions.
- `isTranslated` – always `false`, since ReadTube does not translate; it is kept so the JSON keeps its shape.
- `segments` – the captions with normalized `text`, `start` and `duration`. Automatic captions often overlap.

`--list --json` prints the caption tracks, each with `language`, `languageCode`, `isGenerated`, `isTranslatable` and
`translationLanguages` (what YouTube offers for machine translation).

## Chapters

When the creator lists chapters in the video description, ReadTube reads them by the rules YouTube uses to show them:
lines starting with a timestamp (`0:00`, `12:30` or `1:02:03`), the first at `0:00`, at least three, in ascending
order and each at least 10 seconds long. A description that does not meet them has no chapters; timestamps in prose
are never taken for chapters. YouTube's automatically generated chapters are not in the description and are not
supported.

Markdown then puts each chapter under a heading that links to its start, and paragraphs never cross a chapter
boundary. JSON and `--metadata` include the `chapters` list. Text, SRT and WebVTT are unchanged.

```markdown
## Transcript

### [00:00](https://www.youtube.com/watch?v=aircAruvnKk&t=0s) Introduction example

This is a 3. It's sloppily written and rendered at an extremely low resolution of 28x28 pixels…

### [01:07](https://www.youtube.com/watch?v=aircAruvnKk&t=67s) Series preview
```

## Language selection

1. **Without `--lang`** – the video's original (spoken) language. For videos with several audio tracks (dubbing) it
   is the original audio track; otherwise the language of YouTube's automatic captions, which are generated from the
   audio. Manual captions in that language win over automatic ones. If the original language cannot be determined,
   YouTube's default track is used (it follows the interface language, which ReadTube sets to English).
2. **`--lang cs,en`** – tried in order; the first language with any captions wins. Within one language, manual
   captions win over automatic ones.
3. **Regional variants** – `de` matches `de-DE`, `pt` matches `pt-BR`, and `en-US` matches `en`. Exact matches win;
   `pt-BR` never matches `pt-PT`.
4. **`--generated-only`** – only automatic captions are considered.

ReadTube never returns an unrelated language: if nothing matches, it fails with `LANGUAGE_NOT_AVAILABLE` and lists
the available languages. It does not translate either, because YouTube currently refuses machine translations (see
[Limitations](limitations.md)); fetch the original and translate it yourself. Markdown (`Transcript:`) and JSON
(`isGenerated`) always tell whether you got manual or automatic captions.
