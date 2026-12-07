#!/bin/sh
# Take the manual's pictures into docs/manual/media, from the live app's demo mode:
# the whole window in each view, and one picture per card. Opens a window per shot
# (about 3 s each). The spectrogram pictures of the presets are the README samples
# (docs/media/*.png, from render_demos).
set -e
cd "$(dirname "$0")/.."
OUT=docs/manual/media
mkdir -p "$OUT"
cargo build --release -q -p synthmorph_live
app=target/release/synthmorph_live
shot() { # name, then the demo-mode arguments
  name=$1; shift
  "$app" "$@" --screenshot "$OUT/$name.png" --after 3 >/dev/null
  echo "$OUT/$name.png"
}
# whole windows
shot play    --demo split --preset "Bass + Pad" --part-colours
shot mod     --demo bass --preset "Wobble Bass" --mod
shot fx      --demo arp --preset "Echo Pluck" --fx
shot menu    --demo chords --preset "Warm Pad" --menu
# the open preset menu, cut out of the window
magick "$OUT/menu.png" -crop 600x1110+480+60 +repage "$OUT/menu-crop.png"
# the Play cards
shot parts         --demo split --preset "Bass + Pad" --card Parts
shot spectrogram   --demo split --preset "Bass + Pad" --part-colours --card Spectrogram
shot engine-sine   --demo chords --preset "Soft Organ" --card Engine
shot engine-analog --demo lead --preset "Saw Lead" --card Engine
shot engine-fm     --demo dynamics --preset "Glass EP" --card Engine
shot engine-pluck  --demo arp --preset "Nylon" --card Engine
shot engine-prism  --demo chords --preset "Comb Sweep" --card Engine
shot engine-glyph  --demo spell --preset "Spell Synthmorph" --card Engine
shot engine-organ  --demo chords --preset "Full Organ" --card Engine
shot engine-acid   --demo acid --preset "Acid Line" --card Engine
shot engine-chorale --demo chords --preset "Aah Choir" --card Engine
shot engine-epiano --demo chords --preset "Suitcase" --card Engine
shot engine-drums --demo beat --preset "House Kit" --card Engine
shot engine-hollow --demo chords --preset "Glass Bowl" --card Engine
shot engine-swarm --demo chords --preset "Murmuration" --card Engine
shot engine-orbit --demo bass --preset "Strange Bass" --card Engine
shot engine-strings --demo chords --preset "Velvet Ensemble" --card Engine
shot engine-wavetable --demo chords --preset "Scan Pad" --card Engine
shot engine-pd --demo bass --preset "Kink Bass" --card Engine
shot engine-vector --demo drone --preset "Compass Pad" --card Engine
shot engine-piano --demo dynamics --preset "Concert Grand" --card Engine
shot engine-clav --demo funk --preset "Funk Clav" --card Engine
shot engine-harpsi --demo arp --preset "Concert Harpsichord" --card Engine
shot engine-vibes --demo chords --preset "Ballad Vibes" --card Engine
shot engine-wind --demo lead --preset "Concert Flute" --card Engine
shot engine-bowed --demo lead --preset "Solo Violin" --card Engine
shot engine-west --demo steps --preset "Bongo Ping" --card Engine
shot engine-sync --demo lead --preset "Hard Sync Lead" --card Engine
shot engine-granular --demo chords --preset "Glass Cloud" --card Engine
shot engine-chip --demo lead --preset "Square Lead" --card Engine
shot engine-speech --demo count --preset "Count In" --card Engine
shot engine-theremin --demo swoop --preset "Theremin" --card Engine
shot engine-sitar --demo meend --preset "Sitar" --card Engine
shot engine-reed --demo swell --preset "Paris Musette" --card Engine
shot engine-undertow --demo drone --preset "Shoreline" --card Engine
shot engine-fern --demo solo --preset "Fiddlehead" --card Engine
shot engine-ratchet --demo chords --preset "Clockwork" --card Engine
shot engine-bounce --demo arp --preset "Ping Pong" --card Engine
shot engine-life --demo solo --preset "Sierpinski" --card Engine
shot engine-mesh --demo hits --preset "Tight Drum" --card Engine
shot engine-sympathy --demo chords --preset "Open Strings" --card Engine
shot engine-squall --demo chords --preset "Monsoon" --card Engine
shot engine-rust --demo chords --preset "Old Cassette" --card Engine
shot engine-huddle --demo chords --preset "Gathering" --card Engine
shot engine-shard --demo arp --preset "Glass Shatter" --card Engine
shot engine-drip --demo arp --preset "Cave Drip" --card Engine
shot engine-haze --demo lead --preset "Breath Flute" --card Engine
shot engine-spiral --demo arp --preset "Prime Bells" --card Engine
shot engine-helix --demo chords --preset "Orbit Pad" --card Engine
shot engine-bloom --demo riff --preset "Hold Note" --card Engine
shot engine-just --demo chords --preset "Pure Choir" --card Engine
shot engine-cicada --demo drone --preset "Summer Field" --card Engine
shot engine-corona --demo drone --preset "Morning Field" --card Engine
shot engine-ivory --demo dynamics --preset "Concert Stage" --card Engine
shot engine-walnut --demo bass --preset "Walnut Bass" --card Engine
shot voice         --demo lead --preset "Saw Lead" --card Voice
shot part          --demo split --preset "Bass + Pad" --card Part
shot range         --demo split --preset "Bass + Pad" --card Range
shot master        --demo chords --preset "Init" --card Master
shot keyboard      --demo chords --preset "Soft Organ" --card Keyboard
# the Mod cards
shot envelopes --demo bass --preset "Wobble Bass" --mod --card Envelopes
shot lfos      --demo bass --preset "Wobble Bass" --mod --card LFOs
shot matrix    --demo bass --preset "Wobble Bass" --mod --card Matrix
# the FX cards
shot sends  --demo arp --preset "Echo Pluck" --fx --card Sends
shot chorus --demo chords --preset "Space Pad" --fx --card Chorus
shot delay  --demo arp --preset "Echo Pluck" --fx --card Delay
shot reverb --demo chords --preset "Space Pad" --fx --card Reverb
