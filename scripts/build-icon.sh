#!/bin/sh
# Build the app icon: draw assets/icon/icon.svg (scripts/icon_svg.py: eight part-coloured
# bands merging into one waveform, on a rounded tile at macOS icon proportions), render it
# to icon-1024.png and icon-256.png (the live app's window icon), and make the .icns.
# Needs rsvg-convert (brew install librsvg); sips and iconutil come with macOS.
set -e
cd "$(dirname "$0")/.."
dir=assets/icon
python3 scripts/icon_svg.py > "$dir/icon.svg"
rsvg-convert -w 1024 -h 1024 "$dir/icon.svg" -o "$dir/icon-1024.png"
rsvg-convert -w 256 -h 256 "$dir/icon.svg" -o "$dir/icon-256.png"
tmp=$(mktemp -d)
set=$tmp/Synthmorph.iconset
mkdir -p "$set"
for s in 16 32 128 256 512; do
  rsvg-convert -w $s -h $s "$dir/icon.svg" -o "$set/icon_${s}x${s}.png"
  d=$((s * 2)); rsvg-convert -w $d -h $d "$dir/icon.svg" -o "$set/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$set" -o "$dir/Synthmorph.icns"
rm -rf "$tmp"
echo "wrote $dir/icon.svg, icon-1024.png, icon-256.png, Synthmorph.icns"
