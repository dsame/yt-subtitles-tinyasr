class YtSubtitlesTinyasr < Formula
  desc "Download, transcribe and subtitle YouTube videos or local files with TinyASR"
  homepage "https://github.com/dsame/yt-subtitles-tinyasr"
  # Updated for each release by scripts/update-formula.sh.
  url "https://github.com/dsame/yt-subtitles-tinyasr/archive/refs/tags/v0.1.0.tar.gz"
  sha256 "0000000000000000000000000000000000000000000000000000000000000000"
  license "MIT"
  head "https://github.com/dsame/yt-subtitles-tinyasr.git", branch: "main"

  depends_on "rust" => :build
  depends_on "ffmpeg"
  depends_on "yt-dlp"

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_match "yt-subtitles-tinyasr #{version}", shell_output("#{bin}/yt-subtitles-tinyasr --version")
    assert_match "Usage", shell_output("#{bin}/yt-subtitles-tinyasr --help")
  end
end
