#!/usr/bin/env bash
# Record the showcase videos: one per engine (its presets, 15 s each) and one of the
# multi-part songs (30 s each), with their YouTube text, into OUT
# (default: ~/Movies/Synthmorph Showcase). A video that already exists is skipped, so a
# stopped run resumes where it was. Writes OUT/index.txt: each video, its length and
# its chapter count. Needs ffmpeg. The window must stay open (it may be behind others).
#
#   scripts/record-showcase.sh [OUT] [ID...]     # IDs: engine ids (see --engines) or "songs"
set -euo pipefail
cd "$(dirname "$0")/.."
OUT="${1:-$HOME/Movies/Synthmorph Showcase}"
shift || true
cargo build --release -p synthmorph_live
BIN=target/release/synthmorph_live
mkdir -p "$OUT"
if [ $# -gt 0 ]; then
    ids=("$@")
else
    ids=($("$BIN" --engines) songs)
fi
failed=()
for id in "${ids[@]}"; do
    if [ -f "$OUT/$id.mp4" ] && [ -f "$OUT/$id.txt" ]; then
        echo "skip $id (exists)"
        continue
    fi
    echo "== $id"
    "$BIN" --record "$id" --out "$OUT" | grep -v " s of video in " || true
    [ -f "$OUT/$id.mp4" ] || failed+=("$id")
done
{
    printf '%-14s %8s %9s\n' video length chapters
    for f in "$OUT"/*.mp4; do
        id=$(basename "$f" .mp4)
        secs=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$f")
        chapters=$(ffprobe -v error -show_chapters -of csv=p=0 "$f" | wc -l | tr -d ' ')
        printf '%-14s %5d:%02d %9s\n' "$id" $(( ${secs%.*} / 60 )) $(( ${secs%.*} % 60 )) "$chapters"
    done
} > "$OUT/index.txt"
cat "$OUT/index.txt"
if [ ${#failed[@]} -gt 0 ]; then
    echo "failed: ${failed[*]}" >&2
    exit 1
fi
