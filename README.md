# yt-subtitles-tinyasr

Download, transcribe and subtitle YouTube videos or local files with
[TinyASR](https://huggingface.co/TelegramMessenger/TinyASR). Uses only TinyASR, no Whisper.

Requires `ffmpeg` and `yt-dlp` on PATH (`brew install ffmpeg yt-dlp`) and Rust (`cargo`).

## Build

```bash
cargo build --release
# binary: target/release/yt-subtitles-tinyasr
```

## Usage

```bash
# list language packs
yt-subtitles-tinyasr --list-models

# YouTube video → mp4 with subtitles (default), plus SRT and VTT
yt-subtitles-tinyasr "https://www.youtube.com/watch?v=..." --model en-ru-uk --lang en --srt --vtt

# local video, language auto-detected with tinylid
yt-subtitles-tinyasr talk.mp4 --model bg-sr-hr-bs-sl-mk

# subtitles only (no mp4): audio files and --no-mux give SRT by default
yt-subtitles-tinyasr talk.mp3 --model en-ru-uk --lang en
```

Output names: `<title>.<pack>.mp4`, `.srt`, `.vtt`. `--output <name>` replaces the base name and drops the pack suffix.

Models are downloaded on first use into `~/.yt-subtitles-tinyasr/models`
(override with `--model-dir`). Each pack is about 30–40 MB.

## Options

| Option | Meaning |
|---|---|
| `--model <pack>` | TinyASR language pack, required (e.g. `en-ru-uk`) |
| `--lang <code>` | Recognition language. Omit to detect with tinylid. TinyASR recognizes in exactly one language per run. |
| `--translit off\|lat\|cyr` | Script conversion. Default: `sr` → Cyrillic, `hr` → Latin. |
| `--no-mux`, `--srt`, `--vtt` | Output selection, same rules as the Swift tool |
| `--resolution 144p\|480p\|720p\|1080p` | YouTube video height (default 720p) |
| `--subtitles-lang <code>` | Language tag of the mp4 subtitle track |
| `--verbose` | Per-piece progress |

## Notes

- Language detection hears the first minute of audio. Serbian and Croatian are close, so tinylid can pick `hr` for Serbian speech. Pass `--lang sr` in that case.
- Output is one cue per phrase, split at pauses over 0.8 s and at 6 s maximum.
- TinyASR's paragraph model (tinypar) is not used yet.

## Vendored dependency

`vendor/tinyasr` is a copy of the Rust source of https://github.com/dkaraush/tinyasr
(Apache-2.0, see `vendor/tinyasr/LICENSE`). The exact upstream commit is in `vendor/tinyasr/UPSTREAM_COMMIT`.
The upstream repository is about 2.6 GB with models, so only the source is vendored.
