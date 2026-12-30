#!/usr/bin/env bash
# Point Formula/yt-subtitles-tinyasr.rb at a release tag and fill in the source tarball's sha256.
# Run it after the tag is pushed and its tarball is available on GitHub.
#
# Usage: scripts/update-formula.sh v0.1.0
set -euo pipefail

tag="${1:?usage: scripts/update-formula.sh vX.Y.Z}"
repo="dsame/yt-subtitles-tinyasr"
url="https://github.com/${repo}/archive/refs/tags/${tag}.tar.gz"
formula="$(cd "$(dirname "$0")/.." && pwd)/Formula/yt-subtitles-tinyasr.rb"

sha="$(curl -fsSL "$url" | shasum -a 256 | cut -d' ' -f1)"
echo "sha256 $sha  $url"

perl -0pi -e "s|url \"[^\"]*\"|url \"$url\"|; s|sha256 \"[^\"]*\"|sha256 \"$sha\"|" "$formula"
grep -E '^\s*(url|sha256) ' "$formula"
