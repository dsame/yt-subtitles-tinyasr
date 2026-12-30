mod audio;
mod models;
mod subtitles;
mod transcribe;
mod translit;

use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};
use std::path::{Path, PathBuf};

/// Print a progress line to stderr. Results go to files; progress goes here.
pub fn info(msg: &str) {
    eprintln!("[yt-subtitles-tinyasr] {msg}");
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum Resolution {
    #[value(name = "144p")]
    P144,
    #[value(name = "480p")]
    P480,
    #[value(name = "720p")]
    P720,
    #[value(name = "1080p")]
    P1080,
}

impl Resolution {
    fn height(self) -> u32 {
        match self {
            Resolution::P144 => 144,
            Resolution::P480 => 480,
            Resolution::P720 => 720,
            Resolution::P1080 => 1080,
        }
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "yt-subtitles-tinyasr",
    version,
    about = "Download, transcribe and subtitle YouTube videos or local files with TinyASR."
)]
struct Cli {
    /// YouTube URL, or a local audio or video file
    input: Option<String>,

    /// TinyASR language pack, e.g. en-ru-uk or bg-sr-hr-bs-sl-mk. Run --list-models to see all packs.
    #[arg(long)]
    model: Option<String>,

    /// Recognition language code, e.g. en or sr. Omit to detect it with tinylid.
    #[arg(long)]
    lang: Option<String>,

    /// Output base name without extension. Default: video title or input file name.
    #[arg(long)]
    output: Option<String>,

    /// Write subtitle files only, no mp4.
    #[arg(long)]
    no_mux: bool,

    /// Also write an SRT file.
    #[arg(long)]
    srt: bool,

    /// Also write a VTT file.
    #[arg(long)]
    vtt: bool,

    /// Language tag for the mp4 subtitle track. Default: recognition language.
    #[arg(long)]
    subtitles_lang: Option<String>,

    /// Script conversion. Default: auto (sr → cyr, hr → lat, otherwise off).
    #[arg(long, value_enum)]
    translit: Option<translit::Mode>,

    /// Resolution for YouTube downloads.
    #[arg(long, value_enum, default_value_t = Resolution::P720)]
    resolution: Resolution,

    /// Model cache directory. Default: ~/.yt-subtitles-tinyasr/models
    #[arg(long)]
    model_dir: Option<PathBuf>,

    /// List the TinyASR language packs on Hugging Face and exit.
    #[arg(long)]
    list_models: bool,

    /// Print detailed progress.
    #[arg(long, short)]
    verbose: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.list_models {
        return models::list_packs();
    }

    let input = cli
        .input
        .clone()
        .context("give a YouTube URL or a local file path")?;
    let pack = cli
        .model
        .clone()
        .context("--model is required; run --list-models to see the language packs")?;
    models::check_pack_name(&pack)?;
    let model_dir = cli.model_dir.clone().unwrap_or_else(models::default_dir);

    let is_url = input.starts_with("http://") || input.starts_with("https://");
    if !is_url && !Path::new(&input).is_file() {
        bail!("File not found: {input}");
    }
    let audio_only = !is_url && audio::is_audio_file(Path::new(&input));

    // Same rules as the Swift tool: --no-mux or audio-only input gives subtitle files only.
    let subtitle_mode = cli.no_mux || audio_only;
    let wants_mux = !subtitle_mode;
    let wants_srt = cli.srt || (subtitle_mode && !cli.vtt);
    let wants_vtt = cli.vtt;

    audio::require_tool("ffmpeg", "-version")?;
    if is_url {
        audio::require_tool("yt-dlp", "--version")?;
    }

    let cwd = std::env::current_dir()?;
    let tmp = audio::TempDir::new()?;

    // (base name, file to decode audio from, video to mux into)
    let (base, source, mux_video) = if is_url {
        let base = match &cli.output {
            Some(o) => o.clone(),
            None => audio::sanitize_filename(&audio::video_title(&input)?),
        };
        if wants_mux {
            let video = cwd.join(format!("{base}.mp4"));
            if video.exists() {
                info(&format!("Using cached video: {}", video.display()));
            } else {
                info(&format!("Downloading video ({})...", cli.resolution.height()));
                audio::download_video(&input, cli.resolution.height(), &video)?;
                info(&format!("Saved: {}", video.display()));
            }
            (base, video.clone(), Some(video))
        } else {
            info("Downloading audio...");
            let file = audio::download_audio(&input, &tmp.path(&format!("{base}.m4a")))?;
            (base, file, None)
        }
    } else {
        let path = PathBuf::from(&input);
        let base = match &cli.output {
            Some(o) => o.clone(),
            None => path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "subtitles".to_string()),
        };
        let mux_video = wants_mux.then(|| path.clone());
        (base, path, mux_video)
    };

    // The source file is never touched. Output gets the pack name as suffix, unless --output is set.
    let suffix = if cli.output.is_some() {
        String::new()
    } else {
        format!(".{pack}")
    };
    let out_base = cwd.join(format!("{base}{suffix}"));

    info("Decoding audio to 16 kHz mono...");
    let samples = audio::decode_samples(&source)?;
    if samples.is_empty() {
        bail!("no audio found in {}", source.display());
    }
    info(&format!(
        "{:.1} min of audio",
        samples.len() as f64 / 16_000.0 / 60.0
    ));

    let asr = models::ensure_pack(&model_dir, &pack)?;
    let vad = models::ensure_file(&model_dir, "silero_vad.onnx.gz", "silero_vad.onnx")?;
    let lid = match cli.lang {
        Some(_) => None,
        None => Some(models::ensure_file(&model_dir, "tinylid.bin.gz", "tinylid.bin")?),
    };

    let out = transcribe::run(
        &asr,
        &vad,
        lid.as_deref(),
        &samples,
        cli.lang.as_deref(),
        cli.verbose,
    )?;
    drop(samples);

    if out.pieces.is_empty() {
        info("No speech detected. Nothing written.");
        return Ok(());
    }

    let mut cues = subtitles::cues_from_pieces(&out.pieces);
    let mode = cli
        .translit
        .unwrap_or_else(|| translit::default_for(&out.lang));
    for cue in &mut cues {
        cue.text = translit::transliterate(&cue.text, mode);
    }

    if wants_srt {
        let path = format!("{}.srt", out_base.display());
        subtitles::write_srt(Path::new(&path), &cues)?;
        info(&format!("SRT: {path}"));
    }
    if wants_vtt {
        let path = format!("{}.vtt", out_base.display());
        subtitles::write_vtt(Path::new(&path), &cues)?;
        info(&format!("VTT: {path}"));
    }

    if let Some(video) = mux_video.filter(|_| wants_mux) {
        let srt = tmp.path("subtitles.srt");
        subtitles::write_srt(&srt, &cues)?;
        let mp4 = PathBuf::from(format!("{}.mp4", out_base.display()));
        let sub_lang = cli.subtitles_lang.clone().unwrap_or_else(|| out.lang.clone());
        info("Muxing mp4...");
        audio::mux(&video, &srt, &mp4, &audio::mp4_language(&sub_lang))?;
        info(&format!("MP4: {}", mp4.display()));
    }

    Ok(())
}
