# yt-subtitles-tinyasr

Download, transcribe and subtitle YouTube videos or local files with
[TinyASR](https://huggingface.co/TelegramMessenger/TinyASR). Uses only TinyASR, no Whisper.

Requires `ffmpeg` and `yt-dlp` on PATH (`brew install ffmpeg yt-dlp`).

## Install

**Homebrew** (macOS or Linux). The formula builds from source, so it needs Rust, which Homebrew installs as a build dependency:

```bash
brew tap dsame/yt-subtitles-tinyasr https://github.com/dsame/yt-subtitles-tinyasr
brew install yt-subtitles-tinyasr
# latest main instead of the last release:
brew install --HEAD yt-subtitles-tinyasr
```

**Prebuilt binaries**: download the archive for your platform from the
[Releases](https://github.com/dsame/yt-subtitles-tinyasr/releases) page. Each release has
`SHA256SUMS` to check the downloads. Targets: macOS (Apple silicon and Intel), Linux (x86_64 and arm64),
Windows (x86_64). On Windows, `ffmpeg` and `yt-dlp` must be on PATH too.

**From source** (needs Rust):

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

## Releasing

CI (`.github/workflows/ci.yml`) builds and tests on Linux, macOS and Windows for each push and pull request.

To publish a release:

1. Bump `version` in `Cargo.toml`, commit, and push.
2. Tag and push: `git tag v0.1.0 && git push origin v0.1.0`.
   `.github/workflows/release.yml` builds the five targets and publishes a GitHub Release with `SHA256SUMS`.
3. Point the Homebrew formula at the new tag: `scripts/update-formula.sh v0.1.0`, then commit `Formula/`.

A manual run of the release workflow (`workflow_dispatch`) builds the archives without publishing a release.
