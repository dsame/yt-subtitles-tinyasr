use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

/// A temporary folder, removed when dropped.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> Result<Self> {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "yt-subtitles-tinyasr-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn require_tool(tool: &str, probe_arg: &str) -> Result<()> {
    let probe = Command::new(tool)
        .arg(probe_arg)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match probe {
        Ok(_) => Ok(()),
        Err(_) => bail!("{tool} not found on PATH. Install it with: brew install {tool}"),
    }
}

pub fn is_audio_file(path: &Path) -> bool {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    matches!(
        ext.as_str(),
        "wav" | "mp3" | "m4a" | "aac" | "flac" | "ogg" | "opus" | "wma" | "aiff"
    )
}

/// Filename-safe version of a video title.
pub fn sanitize_filename(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| if "/\\?%*:|\"<>".contains(c) { '_' } else { c })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "subtitles".to_string()
    } else {
        trimmed.to_string()
    }
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Run a tool and capture its output. Fails with the tool's stderr.
fn capture(tool: &str, args: &[String]) -> Result<Output> {
    let out = Command::new(tool)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("running {tool}"))?;
    if !out.status.success() {
        bail!(
            "{tool} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(out)
}

/// Run a tool with its progress output shown to the user.
fn run_visible(tool: &str, args: &[String]) -> Result<()> {
    let status = Command::new(tool)
        .args(args)
        .stdin(Stdio::null())
        .status()
        .with_context(|| format!("running {tool}"))?;
    if !status.success() {
        bail!("{tool} exited with {status}");
    }
    Ok(())
}

pub fn video_title(url: &str) -> Result<String> {
    let out = capture(
        "yt-dlp",
        &["--get-title".into(), "--no-playlist".into(), url.into()],
    )?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Download video and audio merged into an mp4 at most `height` pixels tall.
pub fn download_video(url: &str, height: u32, out: &Path) -> Result<()> {
    let format = format!(
        "bestvideo[ext=mp4][height<={height}]+bestaudio[ext=m4a]/bestvideo[height<={height}]+bestaudio/best[height<={height}]/best"
    );
    run_visible(
        "yt-dlp",
        &[
            "-f".into(),
            format,
            "--extractor-args".into(),
            "youtube:player_client=android".into(),
            "--merge-output-format".into(),
            "mp4".into(),
            "-o".into(),
            s(out),
            "--no-playlist".into(),
            url.into(),
        ],
    )
}

/// Download the audio track of a YouTube video.
pub fn download_audio(url: &str, out: &Path) -> Result<PathBuf> {
    run_visible(
        "yt-dlp",
        &[
            "-f".into(),
            "bestaudio[ext=m4a]/bestaudio/best".into(),
            "--extractor-args".into(),
            "youtube:player_client=android".into(),
            "-o".into(),
            s(out),
            "--no-playlist".into(),
            url.into(),
        ],
    )?;
    Ok(out.to_path_buf())
}

/// Decode the first audio stream to 16 kHz mono f32 samples in [-1, 1].
pub fn decode_samples(input: &Path) -> Result<Vec<f32>> {
    let out = capture(
        "ffmpeg",
        &[
            "-loglevel".into(),
            "error".into(),
            "-i".into(),
            s(input),
            "-vn".into(),
            "-ac".into(),
            "1".into(),
            "-ar".into(),
            "16000".into(),
            "-f".into(),
            "f32le".into(),
            "-".into(),
        ],
    )?;
    Ok(out
        .stdout
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect())
}

/// The 3-letter ISO 639-2 code that mp4 needs for a track language. Two-letter codes are dropped by ffmpeg.
/// Unknown codes become "und" (undetermined).
pub fn mp4_language(code: &str) -> String {
    if code.len() == 3 {
        return code.to_ascii_lowercase();
    }
    let iso = match code.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase().as_str() {
        "en" => "eng", "sr" => "srp", "hr" => "hrv", "bs" => "bos", "sl" => "slv", "mk" => "mkd",
        "bg" => "bul", "ru" => "rus", "uk" => "ukr", "be" => "bel", "de" => "deu", "fr" => "fra",
        "es" => "spa", "it" => "ita", "pt" => "por", "nl" => "nld", "sv" => "swe", "no" | "nb" | "nn" => "nor",
        "da" => "dan", "fi" => "fin", "et" => "est", "lv" => "lav", "lt" => "lit", "pl" => "pol",
        "cs" => "ces", "sk" => "slk", "ro" => "ron", "hu" => "hun", "el" => "ell", "tr" => "tur",
        "ar" => "ara", "fa" => "fas", "he" => "heb", "hi" => "hin", "ur" => "urd", "bn" => "ben",
        "pa" => "pan", "gu" => "guj", "mr" => "mar", "ta" => "tam", "te" => "tel", "kn" => "kan",
        "ml" => "mal", "si" => "sin", "my" => "mya", "km" => "khm", "lo" => "lao", "th" => "tha",
        "vi" => "vie", "zh" => "zho", "ja" => "jpn", "ko" => "kor", "ka" => "kat", "hy" => "hye",
        "az" => "aze", "kk" => "kaz", "ky" => "kir", "tg" => "tgk", "tk" => "tuk", "uz" => "uzb",
        "mn" => "mon", "tt" => "tat", "ba" => "bak", "ku" => "kur", "sq" => "sqi", "is" => "isl",
        "am" => "amh", "as" => "asm", "or" => "ori", "yue" => "yue", "id" => "ind", "ms" => "msa",
        _ => "und",
    };
    iso.to_string()
}

/// Put the subtitles into a copy of the video as a mov_text track. Video and audio are copied, not re-encoded.
pub fn mux(video: &Path, srt: &Path, out: &Path, lang: &str) -> Result<()> {
    capture(
        "ffmpeg",
        &[
            "-loglevel".into(),
            "error".into(),
            "-i".into(),
            s(video),
            "-f".into(),
            "srt".into(),
            "-i".into(),
            s(srt),
            "-c:v".into(),
            "copy".into(),
            "-c:a".into(),
            "copy".into(),
            "-c:s".into(),
            "mov_text".into(),
            "-map".into(),
            "0:v:0".into(),
            "-map".into(),
            "0:a:0".into(),
            "-map".into(),
            "1:s:0".into(),
            "-metadata:s:s:0".into(),
            format!("language={lang}"),
            "-metadata:s:s:0".into(),
            format!("title={lang}"),
            "-y".into(),
            s(out),
        ],
    )?;
    Ok(())
}
