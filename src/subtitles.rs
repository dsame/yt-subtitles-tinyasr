use anyhow::Result;
use std::path::Path;
use tinyasr::Word;

/// Padding added to each side of a cue, in seconds (same as the Swift tool).
const PADDING: f64 = 0.5;
/// A cue is closed after this many seconds.
const MAX_CUE_SECONDS: f64 = 6.0;
/// A cue ending in a sentence mark is closed once it is at least this long.
const MIN_SENTENCE_SECONDS: f64 = 2.0;
/// A silence longer than this starts a new cue.
const PAUSE_SECONDS: f64 = 0.8;
/// A cue is closed once its text reaches this many characters.
const MAX_CUE_CHARS: usize = 84;

/// One subtitle line, in seconds from the start of the audio.
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

/// Group recognized words into subtitle cues.
pub fn cues_from_pieces(pieces: &[Vec<Word>]) -> Vec<Cue> {
    let mut cues = Vec::new();
    let mut cur: Vec<&Word> = Vec::new();
    for piece in pieces {
        for w in piece {
            if let Some(prev) = cur.last() {
                if w.start as f64 - prev.end as f64 > PAUSE_SECONDS {
                    flush(&mut cur, &mut cues);
                }
            }
            cur.push(w);

            let start = cur[0].start as f64;
            let end = w.end as f64;
            let ends_sentence = w.text.trim_end().ends_with(['.', '?', '!', '…']);
            let too_long = end - start >= MAX_CUE_SECONDS;
            let sentence_done = ends_sentence && end - start >= MIN_SENTENCE_SECONDS;
            let too_many_chars = cur.iter().map(|w| w.text.len() + 1).sum::<usize>() >= MAX_CUE_CHARS;
            if too_long || sentence_done || too_many_chars {
                flush(&mut cur, &mut cues);
            }
        }
    }
    flush(&mut cur, &mut cues);
    cues
}

fn flush(cur: &mut Vec<&Word>, cues: &mut Vec<Cue>) {
    if cur.is_empty() {
        return;
    }
    let mut text = String::new();
    for w in cur.iter() {
        let t = w.text.trim();
        if t.is_empty() {
            continue;
        }
        // `join` words are written with no space before them (e.g. Chinese characters).
        if !text.is_empty() && !w.join {
            text.push(' ');
        }
        text.push_str(t);
    }
    let start = cur[0].start as f64;
    let end = cur[cur.len() - 1].end as f64;
    if !text.is_empty() {
        cues.push(Cue { start, end, text });
    }
    cur.clear();
}

/// A cue after padding and overlap resolution.
struct Entry {
    start: f64,
    end: f64,
    text: String,
}

/// Add padding and split any overlap at the midpoint. Drops empty entries.
fn entries(cues: &[Cue]) -> Vec<Entry> {
    let mut e: Vec<Entry> = cues
        .iter()
        .map(|c| Entry {
            start: (c.start - PADDING).max(0.0),
            end: c.end + PADDING,
            text: c.text.clone(),
        })
        .collect();
    for i in 0..e.len().saturating_sub(1) {
        if e[i].end > e[i + 1].start {
            let mid = (e[i].end + e[i + 1].start) / 2.0;
            e[i].end = mid;
            e[i + 1].start = mid;
        }
    }
    e.retain(|x| x.end > x.start && !x.text.is_empty());
    e
}

/// Format seconds as HH:MM:SS<sep>mmm. `sep` is ',' for SRT and '.' for VTT.
fn timestamp(t: f64, sep: char) -> String {
    let t = t.max(0.0);
    let whole = t.floor() as u64;
    let h = whole / 3600;
    let m = (whole % 3600) / 60;
    let s = whole % 60;
    let ms = (((t - whole as f64) * 1000.0) as u64).min(999);
    format!("{h:02}:{m:02}:{s:02}{sep}{ms:03}")
}

pub fn write_srt(path: &Path, cues: &[Cue]) -> Result<()> {
    let mut out = String::new();
    for (i, e) in entries(cues).iter().enumerate() {
        // Numbered in steps of 10, as the Swift tool does, so entries can be inserted by hand.
        out.push_str(&format!("{}\n", (i + 1) * 10));
        out.push_str(&format!(
            "{} --> {}\n",
            timestamp(e.start, ','),
            timestamp(e.end, ',')
        ));
        out.push_str(&format!("{}\n\n", e.text));
    }
    std::fs::write(path, out)?;
    Ok(())
}

pub fn write_vtt(path: &Path, cues: &[Cue]) -> Result<()> {
    let mut out = String::from("WEBVTT\n\n");
    for e in entries(cues) {
        out.push_str(&format!(
            "{} --> {}\n",
            timestamp(e.start, '.'),
            timestamp(e.end, '.')
        ));
        out.push_str(&format!("{}\n\n", e.text));
    }
    std::fs::write(path, out)?;
    Ok(())
}
