use anyhow::{Result, anyhow, bail};
use std::path::Path;
use std::time::Instant;
use tinyasr::{DEFAULT_BEAM, Models, Transcription, Word};

pub struct Output {
    /// The language the recognizer used (the model's own code).
    pub lang: String,
    /// Recognized words, one Vec per piece of audio (sentence-sized, cut at pauses).
    pub pieces: Vec<Vec<Word>>,
}

/// Recognize `samples` (16 kHz mono f32). With `lang: None`, tinylid picks the language first.
pub fn run(
    asr: &Path,
    vad: &Path,
    lid: Option<&Path>,
    samples: &[f32],
    lang: Option<&str>,
    verbose: bool,
) -> Result<Output> {
    let models = Models::load_file(asr, vad)
        .map_err(|e| anyhow!("cannot load {}: {e}", asr.display()))?;

    let lang_code = match (lang, lid) {
        (Some(code), _) => code.to_string(),
        (None, Some(lid_path)) => {
            let mut detector = tinyasr::lid::Model::from_file(lid_path)
                .map_err(|e| anyhow!("cannot load tinylid: {e}"))?;
            let vad_bytes = std::fs::read(vad)?;
            detector
                .set_vad(&vad_bytes)
                .map_err(|e| anyhow!("tinylid VAD: {e}"))?;
            let langs = models.langs();
            let (code, p) = detector
                .detect(detection_window(samples), &langs)
                .ok_or_else(|| anyhow!("language detection found no speech"))?;
            crate::info(&format!("Detected language: {code} (p={p:.2})"));
            code
        }
        (None, None) => bail!("no language given and no tinylid model"),
    };

    let mut t = Transcription::new(&models, &lang_code, DEFAULT_BEAM).map_err(|e| anyhow!(e))?;
    crate::info(&format!("Transcribing as {}...", t.lang()));
    let started = Instant::now();
    t.push(samples);
    t.finish();

    let mut pieces = Vec::new();
    while let Some(piece) = t.next() {
        if verbose {
            crate::info(&format!("  piece {} at {:.1}s", pieces.len() + 1, t.position()));
        }
        if !piece.is_empty() {
            pieces.push(piece);
        }
    }

    let elapsed = started.elapsed().as_secs_f64();
    let audio = t.duration() as f64;
    let speed = if elapsed > 0.0 { audio / elapsed } else { 0.0 };
    crate::info(&format!(
        "Done: {} piece(s) in {elapsed:.1}s, {speed:.1}x realtime",
        pieces.len()
    ));

    Ok(Output {
        lang: t.lang().to_string(),
        pieces,
    })
}

/// The first minute of the audio. tinylid hears only the first 30 s of speech, and it needs speech
/// near the start, so a window from the middle of a recording can land on music.
fn detection_window(samples: &[f32]) -> &[f32] {
    const WINDOW: usize = 60 * 16_000;
    &samples[..samples.len().min(WINDOW)]
}
