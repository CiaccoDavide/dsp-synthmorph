#!/bin/sh
# Fill the generated parts of the manual (see scripts/manual_modules.py), number the pages, write the Markdown copy
# (docs/MANUAL.md, by scripts/manual_md.py), then render docs/manual/manual.html to docs/Synthmorph-Manual.pdf with headless Chrome,
# then recompress the images with Ghostscript when it is installed (9 MB -> 2 MB).
set -e
cd "$(dirname "$0")/.."
if [ -f scripts/manual_modules.py ]; then python3 scripts/manual_modules.py; fi
python3 scripts/number_manual.py
python3 scripts/manual_md.py
CHROME="${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
OUT="$PWD/docs/Synthmorph-Manual.pdf"
RAW="$(mktemp -t manual).pdf"
"$CHROME" --headless=new --disable-gpu --no-pdf-header-footer --allow-file-access-from-files \
  --print-to-pdf="$RAW" "file://$PWD/docs/manual/manual.html" 2>/dev/null
if command -v gs >/dev/null; then
  gs -q -sDEVICE=pdfwrite -dPDFSETTINGS=/printer -sColorConversionStrategy=RGB -dProcessColorModel=/DeviceRGB \
    -dNOPAUSE -dBATCH -sOutputFile="$OUT" "$RAW"
else
  cp "$RAW" "$OUT"
fi
rm -f "$RAW"
echo "wrote docs/Synthmorph-Manual.pdf ($(du -h "$OUT" | cut -f1 | tr -d ' '))"
