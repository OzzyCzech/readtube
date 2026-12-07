# Transcripts: formats, chapters and languages

[ReadTube](../README.md) › Transcripts

The same rules apply to the CLI and the library.

## Output formats

| Format     | Description                                                                                                                                        |
| ---------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| `text`     | Readable paragraphs without metadata. With `timestamps`: one `[mm:ss] text` line per caption.                                                      |
| `markdown` | Title, source, author, duration, language and caption type, then the transcript. With `timestamps`: list items linking to the moment in the video. |
| `json`     | The complete `Transcript` object.                                                                                                                  |
| `srt`      | SubRip subtitles. Overlapping automatic captions are cut at the next cue.                                                                          |
| `vtt`      | WebVTT subtitles with escaped cue text.                                                                                                            |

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

## Chapters

When the creator lists chapters in the video description, ReadTube reads them by the rules YouTube uses to show them:
lines starting with a timestamp (`0:00`, `12:30` or `1:02:03`), the first at `0:00`, at least three, in ascending
order and each at least 10 seconds long. A description that does not meet them has no chapters; timestamps in prose
are never taken for chapters. YouTube's automatically generated chapters are not in the description and are not
supported.

Markdown then puts each chapter under a heading that links to its start, and paragraphs never cross a chapter
boundary (`--no-chapters` or `chapters: false` turns this off). JSON and `--metadata` include the `chapters` list.
Text, SRT and WebVTT are unchanged.

```markdown
## Transcript

### [00:00](https://www.youtube.com/watch?v=aircAruvnKk&t=0s) Introduction example

This is a 3. It's sloppily written and rendered at an extremely low resolution of 28x28 pixels…

### [01:07](https://www.youtube.com/watch?v=aircAruvnKk&t=67s) Series preview
```

## Language selection

The CLI options are `--lang`, `--prefer-generated`, `--generated-only` and `--translate`; the library options are
named below.

1. **No `languages`** – the video's original (spoken) language. For videos with several audio tracks (dubbing) it is
   the original audio track; otherwise the language of YouTube's automatic captions, which are generated from the
   audio. Manual captions in that language win over automatic ones. If the original language cannot be determined,
   YouTube's default track is used (it follows the interface language, which ReadTube sets to English).
2. **`languages: ['cs', 'en']`** – tried in order; the first language with any captions wins. Within one language,
   manual captions win unless `preferGenerated` is set.
3. **Regional variants** – `de` matches `de-DE`, `pt` matches `pt-BR`, and `en-US` matches `en`. Exact matches win;
   `pt-BR` never matches `pt-PT`.
4. **`generatedOnly`** – only automatic captions are considered.
5. **`translateTo: 'de'`** – a native German track is returned as-is if there is one. Otherwise the track selected by
   the rules above is machine-translated by YouTube, if YouTube offers that language (`translationLanguages`).
   YouTube currently refuses these translations; see [Limitations](limitations.md).

ReadTube never silently translates and never returns an unrelated language: if nothing matches, it throws
`LANGUAGE_NOT_AVAILABLE` with the available languages. `isGenerated` and `isTranslated` always tell what you got.
