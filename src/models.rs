use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::Command;

const REPO: &str = "https://huggingface.co/TelegramMessenger/TinyASR";

/// Default cache directory: ~/.yt-subtitles-tinyasr/models
pub fn default_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".yt-subtitles-tinyasr").join("models")
}

/// Pack names come from the command line and become file names, so keep them plain.
pub fn check_pack_name(name: &str) -> Result<()> {
    let ok = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !ok {
        bail!("invalid language pack name: {name:?}");
    }
    Ok(())
}

/// Path of the recognizer file for a pack, e.g. <dir>/en-ru-uk.tzf. Downloads it if missing.
pub fn ensure_pack(dir: &Path, pack: &str) -> Result<PathBuf> {
    ensure_file(dir, &format!("{pack}.tzf.gz"), &format!("{pack}.tzf"))
}

/// Make `local` exist in `dir`, downloading `models/<remote>` from Hugging Face if needed.
/// `.gz` files are unpacked, so `local` is the uncompressed name.
pub fn ensure_file(dir: &Path, remote: &str, local: &str) -> Result<PathBuf> {
    let target = dir.join(local);
    if target.exists() {
        return Ok(target);
    }
    std::fs::create_dir_all(dir)?;

    let url = format!("{REPO}/resolve/main/models/{remote}");
    let downloaded = dir.join(remote);
    crate::info(&format!("Downloading {remote}..."));
    let status = Command::new("curl")
        .args(["-fL", "--retry", "3", "-sS", "-o"])
        .arg(&downloaded)
        .arg(&url)
        .status()
        .context("running curl")?;
    if !status.success() {
        bail!("download failed: {url}");
    }

    if remote.ends_with(".gz") {
        let part = dir.join(format!("{local}.part"));
        unpack_gz(&downloaded, &part)?;
        std::fs::remove_file(&downloaded)?;
        std::fs::rename(&part, &target)?;
    } else {
        std::fs::rename(&downloaded, &target)?;
    }
    Ok(target)
}

/// Write the uncompressed contents of the gzip file `src` to `dst`. Done in Rust, not with `gzip`,
/// which Windows does not ship.
fn unpack_gz(src: &Path, dst: &Path) -> Result<()> {
    let input = std::fs::File::open(src)?;
    let mut decoder = flate2::read::GzDecoder::new(input);
    let mut out = std::fs::File::create(dst)?;
    std::io::copy(&mut decoder, &mut out)
        .with_context(|| format!("cannot unpack {}", src.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn unpack_gz_restores_the_bytes() {
        let dir = std::env::temp_dir().join(format!("yt-sub-unpack-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (src, dst) = (dir.join("pack.tzf.gz"), dir.join("pack.tzf"));

        let payload = b"TZF test payload\n".repeat(1000);
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(&payload).unwrap();
        std::fs::write(&src, enc.finish().unwrap()).unwrap();

        unpack_gz(&src, &dst).unwrap();
        assert_eq!(std::fs::read(&dst).unwrap(), payload);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// Print the language packs available on Hugging Face.
pub fn list_packs() -> Result<()> {
    let url = "https://huggingface.co/api/models/TelegramMessenger/TinyASR/tree/main/models";
    let out = Command::new("curl")
        .args(["-fsSL", url])
        .output()
        .context("running curl")?;
    if !out.status.success() {
        bail!("cannot fetch the pack list from Hugging Face");
    }
    let json: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    let entries = json.as_array().context("unexpected response from Hugging Face")?;
    let mut names: Vec<String> = entries
        .iter()
        .filter_map(|e| e["path"].as_str())
        .filter_map(|p| p.strip_prefix("models/")?.strip_suffix(".tzf.gz"))
        .map(str::to_string)
        .collect();
    names.sort();
    println!("TinyASR language packs ({}):", names.len());
    for name in names {
        println!("  {name}");
    }
    Ok(())
}
