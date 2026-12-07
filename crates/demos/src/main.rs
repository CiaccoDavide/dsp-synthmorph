//! Renders the sound samples and spectrogram pictures for the README and the gallery.
//!
//! ```text
//! cargo run --release -p synthmorph_demos -- [OUT_DIR]   # the README samples (default: docs/media)
//! cargo run --release -p synthmorph_demos -- --gallery   # every preset × every phrase, + docs/SAMPLES.md
//! cargo run --release -p synthmorph_demos -- --only "Walnut Bass" "Thumb Funk"   # just these presets' samples
//! cargo run --release -p synthmorph_demos -- --manual-data PATH   # params, engines, presets as JSON
//! cargo run --release -p synthmorph_demos -- --showcase DIR [NAME…]   # each preset's 15 s showcase piece
//! cargo run --release -p synthmorph_demos -- --songs DIR [NAME…]      # the 30 s showcase songs
//! ```
//!
//! `--manual-data` writes what the manual's generated tables need (scripts/manual_modules.py).
//!
//! Every sample is one of the MIDI phrases in `synthmorph::demo` played through the
//! real engine with a factory preset, exactly as the plugin would render it.
//! Needs `lame` (or `ffmpeg`) on PATH for the MP3s; without either it keeps WAVs.

use realfft::RealFftPlanner;
use std::f32::consts::PI;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use synth_core::Event;
use synthmorph::presets::{factory, Preset};
use synthmorph::ui::Palette;
use synthmorph::{demo, showcase, Engine, Meters, MAX_EVENTS};

const SR: f32 = 48_000.0;
const BLOCK: usize = 512;
const IMG_W: usize = 960;
const IMG_H: usize = 220;
const GALLERY_W: usize = 480;
const GALLERY_H: usize = 110;
const MIN_HZ: f32 = 30.0;
const MAX_HZ: f32 = 18_000.0;
/// The quietest level drawn (black).
const DB_FLOOR: f32 = -75.0;

/// One README sample: a factory preset playing a phrase.
struct Sample {
    stem: &'static str,
    preset: &'static str,
    phrase: &'static str,
}

/// Add a row for every factory preset (`check_coverage` fails otherwise).
const SAMPLES: &[Sample] = &[
    Sample { stem: "init-chords", preset: "Init", phrase: "chords" },
    Sample { stem: "organ-chords", preset: "Soft Organ", phrase: "chords" },
    Sample { stem: "pluck-arp", preset: "Sine Pluck", phrase: "arp" },
    Sample { stem: "layer-lead", preset: "Wide Layer", phrase: "lead" },
    Sample { stem: "glide-lead", preset: "Glide Lead", phrase: "lead" },
    Sample { stem: "split-bass-keys", preset: "Split Bass + Keys", phrase: "split" },
    Sample { stem: "wobble-bass", preset: "Wobble Bass", phrase: "bass" },
    Sample { stem: "analog-bass", preset: "Analog Bass", phrase: "bass" },
    Sample { stem: "saw-lead", preset: "Saw Lead", phrase: "lead" },
    Sample { stem: "warm-pad", preset: "Warm Pad", phrase: "chords" },
    Sample { stem: "synth-brass", preset: "Synth Brass", phrase: "chords" },
    Sample { stem: "square-pluck", preset: "Square Pluck", phrase: "arp" },
    Sample { stem: "echo-pluck", preset: "Echo Pluck", phrase: "arp" },
    Sample { stem: "space-pad", preset: "Space Pad", phrase: "chords" },
    Sample { stem: "pwm-strings", preset: "PWM Strings", phrase: "chords" },
    Sample { stem: "night-wind", preset: "Night Wind", phrase: "drone" },
    Sample { stem: "laser-zap", preset: "Laser Zap", phrase: "steps" },
    Sample { stem: "chord-stab", preset: "Chord Stab", phrase: "comp" },
    Sample { stem: "noise-snap", preset: "Noise Snap", phrase: "beat" },
    Sample { stem: "chorus-keys", preset: "Chorus Keys", phrase: "chords" },
    Sample { stem: "sub-drop", preset: "Sub Drop", phrase: "hits" },
    Sample { stem: "sine-whistle", preset: "Sine Whistle", phrase: "lead" },
    Sample { stem: "tremolo-keys", preset: "Tremolo Keys", phrase: "pedal" },
    Sample { stem: "tin-lullaby", preset: "Tin Lullaby", phrase: "nocturne" },
    Sample { stem: "robot-chatter", preset: "Robot Chatter", phrase: "drone" },
    Sample { stem: "glass-ep", preset: "Glass EP", phrase: "dynamics" },
    Sample { stem: "tubular-bell", preset: "Tubular Bell", phrase: "lead" },
    Sample { stem: "fm-slap-bass", preset: "FM Slap Bass", phrase: "bass" },
    Sample { stem: "marimba", preset: "Marimba", phrase: "arp" },
    Sample { stem: "crystal-pad", preset: "Crystal Pad", phrase: "chords" },
    Sample { stem: "metal-clang", preset: "Metal Clang", phrase: "arp" },
    Sample { stem: "opal-horns", preset: "Opal Horns", phrase: "chords" },
    Sample { stem: "teak-block", preset: "Teak Block", phrase: "steps" },
    Sample { stem: "feedback-lead", preset: "Feedback Lead", phrase: "lead" },
    Sample { stem: "opal-celesta", preset: "Opal Celesta", phrase: "cadence" },
    Sample { stem: "dial-static", preset: "Dial Static", phrase: "drone" },
    Sample { stem: "nylon", preset: "Nylon", phrase: "arp" },
    Sample { stem: "steel-pick", preset: "Steel Pick", phrase: "chords" },
    Sample { stem: "harp", preset: "Harp", phrase: "arp" },
    Sample { stem: "koto", preset: "Koto", phrase: "lead" },
    Sample { stem: "muted-bass", preset: "Muted Bass", phrase: "bass" },
    Sample { stem: "kalimba", preset: "Kalimba", phrase: "arp" },
    Sample { stem: "twelve-string", preset: "Twelve String", phrase: "pedal" },
    Sample { stem: "pizz-strings", preset: "Pizz Strings", phrase: "waltz" },
    Sample { stem: "gut-bass", preset: "Gut Bass", phrase: "funk" },
    Sample { stem: "bright-dulcimer", preset: "Bright Dulcimer", phrase: "arp" },
    Sample { stem: "morning-dew", preset: "Morning Dew", phrase: "steps" },
    Sample { stem: "hollow-reed", preset: "Hollow Reed", phrase: "lead" },
    Sample { stem: "glass-bells", preset: "Glass Bells", phrase: "arp" },
    Sample { stem: "comb-sweep", preset: "Comb Sweep", phrase: "chords" },
    Sample { stem: "shimmer-pad", preset: "Shimmer Pad", phrase: "chords" },
    Sample { stem: "spectral-pluck", preset: "Spectral Pluck", phrase: "arp" },
    Sample { stem: "even-pipes", preset: "Even Pipes", phrase: "chords" },
    Sample { stem: "bronze-gong", preset: "Bronze Gong", phrase: "hits" },
    Sample { stem: "formant-wah", preset: "Formant Wah", phrase: "riff" },
    Sample { stem: "buzzsaw-bass", preset: "Buzzsaw Bass", phrase: "bass" },
    Sample { stem: "partial-drift", preset: "Partial Drift", phrase: "drone" },
    Sample { stem: "spell-synthmorph", preset: "Spell Synthmorph", phrase: "spell" },
    Sample { stem: "heartbeat", preset: "Heartbeat", phrase: "lead" },
    Sample { stem: "star-arp", preset: "Star Arp", phrase: "arp" },
    Sample { stem: "pixel-rain", preset: "Pixel Rain", phrase: "chords" },
    Sample { stem: "love-letter", preset: "Love Letter", phrase: "spell" },
    Sample { stem: "moon-rise", preset: "Moon Rise", phrase: "drone" },
    Sample { stem: "digit-keys", preset: "Digit Keys", phrase: "count" },
    Sample { stem: "spiral-loop", preset: "Spiral Loop", phrase: "chords" },
    Sample { stem: "drawn-bass", preset: "Drawn Bass", phrase: "bass" },
    Sample { stem: "full-organ", preset: "Full Organ", phrase: "chords" },
    Sample { stem: "jazz-perc", preset: "Jazz Perc", phrase: "comp" },
    Sample { stem: "rock-organ", preset: "Rock Organ", phrase: "chords" },
    Sample { stem: "flute", preset: "Flute", phrase: "lead" },
    Sample { stem: "gospel-bass", preset: "Gospel Bass", phrase: "bass" },
    Sample { stem: "chapel-stops", preset: "Chapel Stops", phrase: "chords" },
    Sample { stem: "ballad-perc", preset: "Ballad Perc", phrase: "cadence" },
    Sample { stem: "bubble-organ", preset: "Bubble Organ", phrase: "funk" },
    Sample { stem: "pipe-whistle", preset: "Pipe Whistle", phrase: "riff" },
    Sample { stem: "growl-swell", preset: "Growl Swell", phrase: "swell" },
    Sample { stem: "acid-line", preset: "Acid Line", phrase: "acid" },
    Sample { stem: "square-acid", preset: "Square Acid", phrase: "acid" },
    Sample { stem: "rubber-bass", preset: "Rubber Bass", phrase: "bass" },
    Sample { stem: "acid-scream", preset: "Acid Scream", phrase: "acid" },
    Sample { stem: "filter-tide", preset: "Filter Tide", phrase: "drone" },
    Sample { stem: "sub-square", preset: "Sub Square", phrase: "hits" },
    Sample { stem: "acid-rain", preset: "Acid Rain", phrase: "arp" },
    Sample { stem: "chirp-lead", preset: "Chirp Lead", phrase: "lead" },
    Sample { stem: "zap-kit", preset: "Zap Kit", phrase: "beat" },
    Sample { stem: "aah-choir", preset: "Aah Choir", phrase: "chords" },
    Sample { stem: "ooh-pad", preset: "Ooh Pad", phrase: "chords" },
    Sample { stem: "talking-bass", preset: "Talking Bass", phrase: "bass" },
    Sample { stem: "soprano-lead", preset: "Soprano Lead", phrase: "lead" },
    Sample { stem: "robot-speech", preset: "Robot Speech", phrase: "arp" },
    Sample { stem: "monk-drone", preset: "Monk Drone", phrase: "drone" },
    Sample { stem: "small-voices", preset: "Small Voices", phrase: "cadence" },
    Sample { stem: "hum-pluck", preset: "Hum Pluck", phrase: "arp" },
    Sample { stem: "whisper-pad", preset: "Whisper Pad", phrase: "chords" },
    Sample { stem: "wah-voice", preset: "Wah Voice", phrase: "riff" },
    Sample { stem: "suitcase", preset: "Suitcase", phrase: "chords" },
    Sample { stem: "bell-keys", preset: "Bell Keys", phrase: "dynamics" },
    Sample { stem: "barking-tines", preset: "Barking Tines", phrase: "dynamics" },
    Sample { stem: "reed-piano", preset: "Reed Piano", phrase: "chords" },
    Sample { stem: "soft-reed", preset: "Soft Reed", phrase: "arp" },
    Sample { stem: "tine-bass", preset: "Tine Bass", phrase: "bass" },
    Sample { stem: "music-box", preset: "Music Box", phrase: "arp" },
    Sample { stem: "wah-reed", preset: "Wah Reed", phrase: "funk" },
    Sample { stem: "dream-tines", preset: "Dream Tines", phrase: "pedal" },
    Sample { stem: "round-keys", preset: "Round Keys", phrase: "comp" },
    Sample { stem: "boom-kit", preset: "Boom Kit", phrase: "beat" },
    Sample { stem: "house-kit", preset: "House Kit", phrase: "beat" },
    Sample { stem: "electro-kit", preset: "Electro Kit", phrase: "beat" },
    Sample { stem: "sub-kick", preset: "Sub Kick", phrase: "beat" },
    Sample { stem: "dusty-kit", preset: "Dusty Kit", phrase: "beat" },
    Sample { stem: "dry-kit", preset: "Dry Kit", phrase: "beat" },
    Sample { stem: "hall-kit", preset: "Hall Kit", phrase: "beat" },
    Sample { stem: "clank-kit", preset: "Clank Kit", phrase: "beat" },
    Sample { stem: "timbale-kit", preset: "Timbale Kit", phrase: "beat" },
    Sample { stem: "wood-marimba", preset: "Wood Marimba", phrase: "arp" },
    Sample { stem: "glass-bowl", preset: "Glass Bowl", phrase: "chords" },
    Sample { stem: "bowed-metal", preset: "Bowed Metal", phrase: "drone" },
    Sample { stem: "steel-flute", preset: "Steel Flute", phrase: "lead" },
    Sample { stem: "gong-hit", preset: "Gong Hit", phrase: "hits" },
    Sample { stem: "thumb-piano", preset: "Thumb Piano", phrase: "arp" },
    Sample { stem: "singing-glass", preset: "Singing Glass", phrase: "chords" },
    Sample { stem: "wood-pipe", preset: "Wood Pipe", phrase: "breaths" },
    Sample { stem: "tower-bells", preset: "Tower Bells", phrase: "hits" },
    Sample { stem: "log-drum", preset: "Log Drum", phrase: "bass" },
    Sample { stem: "murmuration", preset: "Murmuration", phrase: "chords" },
    Sample { stem: "hive-lead", preset: "Hive Lead", phrase: "lead" },
    Sample { stem: "calm-choir", preset: "Calm Choir", phrase: "chords" },
    Sample { stem: "starling-drone", preset: "Starling Drone", phrase: "drone" },
    Sample { stem: "dispersal-pad", preset: "Dispersal Pad", phrase: "chords" },
    Sample { stem: "flock-bass", preset: "Flock Bass", phrase: "bass" },
    Sample { stem: "homing-pluck", preset: "Homing Pluck", phrase: "arp" },
    Sample { stem: "dawn-chorus", preset: "Dawn Chorus", phrase: "count" },
    Sample { stem: "flutter-strings", preset: "Flutter Strings", phrase: "cadence" },
    Sample { stem: "locust-rise", preset: "Locust Rise", phrase: "drone" },
    Sample { stem: "strange-bass", preset: "Strange Bass", phrase: "bass" },
    Sample { stem: "butterfly-lead", preset: "Butterfly Lead", phrase: "lead" },
    Sample { stem: "circuit-drone", preset: "Circuit Drone", phrase: "drone" },
    Sample { stem: "period-doubling", preset: "Period Doubling", phrase: "chords" },
    Sample { stem: "spark-pluck", preset: "Spark Pluck", phrase: "arp" },
    Sample { stem: "scroll-bass", preset: "Scroll Bass", phrase: "acid" },
    Sample { stem: "storm-pad", preset: "Storm Pad", phrase: "chords" },
    Sample { stem: "static-hits", preset: "Static Hits", phrase: "steps" },
    Sample { stem: "tame-keys", preset: "Tame Keys", phrase: "dynamics" },
    Sample { stem: "velvet-ensemble", preset: "Velvet Ensemble", phrase: "chords" },
    Sample { stem: "slow-swell", preset: "Slow Swell", phrase: "drone" },
    Sample { stem: "bright-section", preset: "Bright Section", phrase: "chords" },
    Sample { stem: "cello-bass", preset: "Cello Bass", phrase: "bass" },
    Sample { stem: "solo-viola", preset: "Solo Viola", phrase: "lead" },
    Sample { stem: "shimmer-strings", preset: "Shimmer Strings", phrase: "chords" },
    Sample { stem: "string-stabs", preset: "String Stabs", phrase: "funk" },
    Sample { stem: "static-strings", preset: "Static Strings", phrase: "comp" },
    Sample { stem: "pizzicato", preset: "Pizzicato", phrase: "arp" },
    Sample { stem: "tidal-strings", preset: "Tidal Strings", phrase: "drone" },
    Sample { stem: "scan-pad", preset: "Scan Pad", phrase: "chords" },
    Sample { stem: "vowel-bass", preset: "Vowel Bass", phrase: "bass" },
    Sample { stem: "digital-bells", preset: "Digital Bells", phrase: "arp" },
    Sample { stem: "sync-lead", preset: "Sync Lead", phrase: "lead" },
    Sample { stem: "fold-sweep", preset: "Fold Sweep", phrase: "drone" },
    Sample { stem: "fold-growl", preset: "Fold Growl", phrase: "bass" },
    Sample { stem: "stepped-pulse", preset: "Stepped Pulse", phrase: "arp" },
    Sample { stem: "vowel-mist", preset: "Vowel Mist", phrase: "cadence" },
    Sample { stem: "table-organ", preset: "Table Organ", phrase: "comp" },
    Sample { stem: "sync-brass", preset: "Sync Brass", phrase: "dynamics" },
    Sample { stem: "kink-bass", preset: "Kink Bass", phrase: "bass" },
    Sample { stem: "phase-brass", preset: "Phase Brass", phrase: "chords" },
    Sample { stem: "reso-sweep", preset: "Reso Sweep", phrase: "chords" },
    Sample { stem: "alternate-keys", preset: "Alternate Keys", phrase: "arp" },
    Sample { stem: "ring-bell", preset: "Ring Bell", phrase: "lead" },
    Sample { stem: "bent-lead", preset: "Bent Lead", phrase: "lead" },
    Sample { stem: "reso-pluck", preset: "Reso Pluck", phrase: "arp" },
    Sample { stem: "phase-strings", preset: "Phase Strings", phrase: "chords" },
    Sample { stem: "phase-organ", preset: "Phase Organ", phrase: "comp" },
    Sample { stem: "ring-drone", preset: "Ring Drone", phrase: "drone" },
    Sample { stem: "compass-pad", preset: "Compass Pad", phrase: "drone" },
    Sample { stem: "vowel-drift", preset: "Vowel Drift", phrase: "chords" },
    Sample { stem: "sweep-bass", preset: "Sweep Bass", phrase: "bass" },
    Sample { stem: "spinning-glass", preset: "Spinning Glass", phrase: "arp" },
    Sample { stem: "wander-keys", preset: "Wander Keys", phrase: "lead" },
    Sample { stem: "compass-lead", preset: "Compass Lead", phrase: "lead" },
    Sample { stem: "dust-storm", preset: "Dust Storm", phrase: "drone" },
    Sample { stem: "diamond-bass", preset: "Diamond Bass", phrase: "acid" },
    Sample { stem: "tilt-organ", preset: "Tilt Organ", phrase: "comp" },
    Sample { stem: "compass-brass", preset: "Compass Brass", phrase: "chords" },
    Sample { stem: "concert-grand", preset: "Concert Grand", phrase: "dynamics" },
    Sample { stem: "bright-grand", preset: "Bright Grand", phrase: "chords" },
    Sample { stem: "upright", preset: "Upright", phrase: "pedal" },
    Sample { stem: "felt-piano", preset: "Felt Piano", phrase: "pedal" },
    Sample { stem: "honky-keys", preset: "Honky Keys", phrase: "split" },
    Sample { stem: "mist-piano", preset: "Mist Piano", phrase: "nocturne" },
    Sample { stem: "tack-piano", preset: "Tack Piano", phrase: "comp" },
    Sample { stem: "wire-bells", preset: "Wire Bells", phrase: "arp" },
    Sample { stem: "rising-keys", preset: "Rising Keys", phrase: "chords" },
    Sample { stem: "grand-bass", preset: "Grand Bass", phrase: "bass" },
    Sample { stem: "funk-clav", preset: "Funk Clav", phrase: "funk" },
    Sample { stem: "auto-wah-clav", preset: "Auto Wah Clav", phrase: "funk" },
    Sample { stem: "muted-snap", preset: "Muted Snap", phrase: "arp" },
    Sample { stem: "clav-bass", preset: "Clav Bass", phrase: "bass" },
    Sample { stem: "thin-clav", preset: "Thin Clav", phrase: "chords" },
    Sample { stem: "wah-lead", preset: "Wah Lead", phrase: "lead" },
    Sample { stem: "fuzz-snap", preset: "Fuzz Snap", phrase: "riff" },
    Sample { stem: "open-ring", preset: "Open Ring", phrase: "pedal" },
    Sample { stem: "felt-tap", preset: "Felt Tap", phrase: "steps" },
    Sample { stem: "step-wah", preset: "Step Wah", phrase: "funk" },
    Sample { stem: "concert-harpsichord", preset: "Concert Harpsichord", phrase: "arp" },
    Sample { stem: "single-eight", preset: "Single Eight", phrase: "chords" },
    Sample { stem: "lute-stop", preset: "Lute Stop", phrase: "lead" },
    Sample { stem: "buff-pizzicato", preset: "Buff Pizzicato", phrase: "bass" },
    Sample { stem: "sixties-pop", preset: "Sixties Pop", phrase: "chords" },
    Sample { stem: "little-spinet", preset: "Little Spinet", phrase: "lead" },
    Sample { stem: "wide-shimmer", preset: "Wide Shimmer", phrase: "cadence" },
    Sample { stem: "continuo-bass", preset: "Continuo Bass", phrase: "bass" },
    Sample { stem: "quill-scratch", preset: "Quill Scratch", phrase: "funk" },
    Sample { stem: "soft-leather", preset: "Soft Leather", phrase: "dynamics" },
    Sample { stem: "ballad-vibes", preset: "Ballad Vibes", phrase: "chords" },
    Sample { stem: "dry-vibes", preset: "Dry Vibes", phrase: "lead" },
    Sample { stem: "slow-motor", preset: "Slow Motor", phrase: "chords" },
    Sample { stem: "glockenspiel", preset: "Glockenspiel", phrase: "arp" },
    Sample { stem: "celesta-box", preset: "Celesta Box", phrase: "arp" },
    Sample { stem: "halo-bars", preset: "Halo Bars", phrase: "chords" },
    Sample { stem: "hollow-bars", preset: "Hollow Bars", phrase: "riff" },
    Sample { stem: "fast-tremolo", preset: "Fast Tremolo", phrase: "comp" },
    Sample { stem: "low-bars", preset: "Low Bars", phrase: "bass" },
    Sample { stem: "ice-drops", preset: "Ice Drops", phrase: "steps" },
    Sample { stem: "concert-flute", preset: "Concert Flute", phrase: "lead" },
    Sample { stem: "low-clarinet", preset: "Low Clarinet", phrase: "lead" },
    Sample { stem: "pan-pipes", preset: "Pan Pipes", phrase: "breaths" },
    Sample { stem: "shakuhachi-air", preset: "Shakuhachi Air", phrase: "breaths" },
    Sample { stem: "breath-pad", preset: "Breath Pad", phrase: "chords" },
    Sample { stem: "jazz-flute", preset: "Jazz Flute", phrase: "riff" },
    Sample { stem: "clarinet-choir", preset: "Clarinet Choir", phrase: "cadence" },
    Sample { stem: "woody-bass", preset: "Woody Bass", phrase: "bass" },
    Sample { stem: "chiff-pipes", preset: "Chiff Pipes", phrase: "count" },
    Sample { stem: "bottle-blow", preset: "Bottle Blow", phrase: "drone" },
    Sample { stem: "solo-violin", preset: "Solo Violin", phrase: "lead" },
    Sample { stem: "cello", preset: "Cello", phrase: "bowing" },
    Sample { stem: "pizz-bass", preset: "Pizz Bass", phrase: "bass" },
    Sample { stem: "ponticello", preset: "Ponticello", phrase: "lead" },
    Sample { stem: "muted-violin", preset: "Muted Violin", phrase: "lead" },
    Sample { stem: "string-quartet", preset: "String Quartet", phrase: "chords" },
    Sample { stem: "tremolo-bows", preset: "Tremolo Bows", phrase: "chords" },
    Sample { stem: "arco-bass", preset: "Arco Bass", phrase: "bass" },
    Sample { stem: "flautando", preset: "Flautando", phrase: "swell" },
    Sample { stem: "col-legno", preset: "Col Legno", phrase: "arp" },
    Sample { stem: "grit-drone", preset: "Grit Drone", phrase: "drone" },
    Sample { stem: "bongo-ping", preset: "Bongo Ping", phrase: "steps" },
    Sample { stem: "folded-bass", preset: "Folded Bass", phrase: "bass" },
    Sample { stem: "clang-bell", preset: "Clang Bell", phrase: "arp" },
    Sample { stem: "growl-lead", preset: "Growl Lead", phrase: "lead" },
    Sample { stem: "wood-drone", preset: "Wood Drone", phrase: "chords" },
    Sample { stem: "vactrol-pluck", preset: "Vactrol Pluck", phrase: "arp" },
    Sample { stem: "folded-pad", preset: "Folded Pad", phrase: "cadence" },
    Sample { stem: "ping-bass", preset: "Ping Bass", phrase: "acid" },
    Sample { stem: "tin-drum", preset: "Tin Drum", phrase: "funk" },
    Sample { stem: "static-garden", preset: "Static Garden", phrase: "drone" },
    Sample { stem: "hard-sync-lead", preset: "Hard Sync Lead", phrase: "lead" },
    Sample { stem: "rip-bass", preset: "Rip Bass", phrase: "bass" },
    Sample { stem: "rising-sync", preset: "Rising Sync", phrase: "lead" },
    Sample { stem: "brass-stab", preset: "Brass Stab", phrase: "chords" },
    Sample { stem: "ring-mod-bell", preset: "Ring Mod Bell", phrase: "arp" },
    Sample { stem: "slow-tear", preset: "Slow Tear", phrase: "chords" },
    Sample { stem: "zap-pluck", preset: "Zap Pluck", phrase: "arp" },
    Sample { stem: "bite-keys", preset: "Bite Keys", phrase: "dynamics" },
    Sample { stem: "random-rip", preset: "Random Rip", phrase: "drone" },
    Sample { stem: "torn-lead", preset: "Torn Lead", phrase: "riff" },
    Sample { stem: "glass-cloud", preset: "Glass Cloud", phrase: "chords" },
    Sample { stem: "choir-drift", preset: "Choir Drift", phrase: "drone" },
    Sample { stem: "bell-dust", preset: "Bell Dust", phrase: "arp" },
    Sample { stem: "morph-pad", preset: "Morph Pad", phrase: "chords" },
    Sample { stem: "air-texture", preset: "Air Texture", phrase: "drone" },
    Sample { stem: "formant-voice", preset: "Formant Voice", phrase: "lead" },
    Sample { stem: "grain-bass", preset: "Grain Bass", phrase: "bass" },
    Sample { stem: "dusty-organ", preset: "Dusty Organ", phrase: "comp" },
    Sample { stem: "frozen-strings", preset: "Frozen Strings", phrase: "chords" },
    Sample { stem: "tape-stutter", preset: "Tape Stutter", phrase: "lead" },
    Sample { stem: "octave-halo", preset: "Octave Halo", phrase: "drone" },
    Sample { stem: "square-lead", preset: "Square Lead", phrase: "lead" },
    Sample { stem: "triangle-bass", preset: "Triangle Bass", phrase: "bass" },
    Sample { stem: "tracker-chord", preset: "Tracker Chord", phrase: "arp" },
    Sample { stem: "sync-sweep", preset: "Sync Sweep", phrase: "lead" },
    Sample { stem: "laser-coin", preset: "Laser Coin", phrase: "arp" },
    Sample { stem: "noise-kit", preset: "Noise Kit", phrase: "beat" },
    Sample { stem: "bit-bells", preset: "Bit Bells", phrase: "cadence" },
    Sample { stem: "pulse-pad", preset: "Pulse Pad", phrase: "chords" },
    Sample { stem: "bit-bass", preset: "Bit Bass", phrase: "acid" },
    Sample { stem: "zap-toms", preset: "Zap Toms", phrase: "steps" },
    Sample { stem: "power-up", preset: "Power Up", phrase: "count" },
    Sample { stem: "count-in", preset: "Count In", phrase: "count" },
    Sample { stem: "robot-hello", preset: "Robot Hello", phrase: "lead" },
    Sample { stem: "ooh-machine", preset: "Ooh Machine", phrase: "chords" },
    Sample { stem: "speak-keys", preset: "Speak Keys", phrase: "arp" },
    Sample { stem: "morph-scrub", preset: "Morph Scrub", phrase: "drone" },
    Sample { stem: "big-voice", preset: "Big Voice", phrase: "bass" },
    Sample { stem: "yeah-lead", preset: "Yeah Lead", phrase: "lead" },
    Sample { stem: "hush-choir", preset: "Hush Choir", phrase: "cadence" },
    Sample { stem: "beat-talk", preset: "Beat Talk", phrase: "beat" },
    Sample { stem: "go-stop", preset: "Go Stop", phrase: "steps" },
    Sample { stem: "theremin", preset: "Theremin", phrase: "swoop" },
    Sample { stem: "space-signal", preset: "Space Signal", phrase: "swoop" },
    Sample { stem: "ondes-palm", preset: "Ondes Palm", phrase: "lead" },
    Sample { stem: "gong-ondes", preset: "Gong Ondes", phrase: "lead" },
    Sample { stem: "nasal-ondes", preset: "Nasal Ondes", phrase: "lead" },
    Sample { stem: "hum-bass", preset: "Hum Bass", phrase: "bass" },
    Sample { stem: "ghost-pad", preset: "Ghost Pad", phrase: "chords" },
    Sample { stem: "night-whistle", preset: "Night Whistle", phrase: "lead" },
    Sample { stem: "spring-pluck", preset: "Spring Pluck", phrase: "arp" },
    Sample { stem: "singing-saw", preset: "Singing Saw", phrase: "breaths" },
    Sample { stem: "sitar", preset: "Sitar", phrase: "meend" },
    Sample { stem: "bright-jawari", preset: "Bright Jawari", phrase: "lead" },
    Sample { stem: "taraf-drone", preset: "Taraf Drone", phrase: "drone" },
    Sample { stem: "raga-arp", preset: "Raga Arp", phrase: "arp" },
    Sample { stem: "dark-surbahar", preset: "Dark Surbahar", phrase: "bass" },
    Sample { stem: "bloom-strings", preset: "Bloom Strings", phrase: "chords" },
    Sample { stem: "dry-wire", preset: "Dry Wire", phrase: "funk" },
    Sample { stem: "slide-sitar", preset: "Slide Sitar", phrase: "riff" },
    Sample { stem: "chikari-strum", preset: "Chikari Strum", phrase: "steps" },
    Sample { stem: "marwa-dusk", preset: "Marwa Dusk", phrase: "rub" },
    Sample { stem: "paris-musette", preset: "Paris Musette", phrase: "swell" },
    Sample { stem: "harmonium", preset: "Harmonium", phrase: "chords" },
    Sample { stem: "blues-harp", preset: "Blues Harp", phrase: "lead" },
    Sample { stem: "tango-reeds", preset: "Tango Reeds", phrase: "comp" },
    Sample { stem: "reed-bass", preset: "Reed Bass", phrase: "bass" },
    Sample { stem: "musette-waltz", preset: "Musette Waltz", phrase: "waltz" },
    Sample { stem: "drone-box", preset: "Drone Box", phrase: "drone" },
    Sample { stem: "grand-bellows", preset: "Grand Bellows", phrase: "cadence" },
    Sample { stem: "piccolo-reed", preset: "Piccolo Reed", phrase: "lead" },
    Sample { stem: "cupped-hands", preset: "Cupped Hands", phrase: "chords" },
    Sample { stem: "busker", preset: "Busker", phrase: "funk" },
    Sample { stem: "shoreline", preset: "Shoreline", phrase: "drone" },
    Sample { stem: "night-swell", preset: "Night Swell", phrase: "chords" },
    Sample { stem: "spray-lead", preset: "Spray Lead", phrase: "lead" },
    Sample { stem: "breaker-bass", preset: "Breaker Bass", phrase: "bass" },
    Sample { stem: "tide-pool", preset: "Tide Pool", phrase: "arp" },
    Sample { stem: "spindrift", preset: "Spindrift", phrase: "steps" },
    Sample { stem: "sea-hum", preset: "Sea Hum", phrase: "pedal" },
    Sample { stem: "storm-surge", preset: "Storm Surge", phrase: "hits" },
    Sample { stem: "riptide", preset: "Riptide", phrase: "breaths" },
    Sample { stem: "deep-current", preset: "Deep Current", phrase: "cadence" },
    Sample { stem: "fiddlehead", preset: "Fiddlehead", phrase: "solo" },
    Sample { stem: "koch-organ", preset: "Koch Organ", phrase: "chords" },
    Sample { stem: "endless-frond", preset: "Endless Frond", phrase: "drone" },
    Sample { stem: "bramble-lead", preset: "Bramble Lead", phrase: "lead" },
    Sample { stem: "ratio-bells", preset: "Ratio Bells", phrase: "arp" },
    Sample { stem: "frond-bass", preset: "Frond Bass", phrase: "bass" },
    Sample { stem: "stair-keys", preset: "Stair Keys", phrase: "comp" },
    Sample { stem: "moss-pad", preset: "Moss Pad", phrase: "pedal" },
    Sample { stem: "spore-pluck", preset: "Spore Pluck", phrase: "steps" },
    Sample { stem: "thicket", preset: "Thicket", phrase: "rub" },
    Sample { stem: "clockwork", preset: "Clockwork", phrase: "chords" },
    Sample { stem: "phase-drift", preset: "Phase Drift", phrase: "drone" },
    Sample { stem: "rhythm-to-tone", preset: "Rhythm to Tone", phrase: "lead" },
    Sample { stem: "gear-bass", preset: "Gear Bass", phrase: "bass" },
    Sample { stem: "tick-arp", preset: "Tick Arp", phrase: "arp" },
    Sample { stem: "ratchet-roll", preset: "Ratchet Roll", phrase: "hits" },
    Sample { stem: "telegraph", preset: "Telegraph", phrase: "lead" },
    Sample { stem: "hailstones", preset: "Hailstones", phrase: "chords" },
    Sample { stem: "escapement", preset: "Escapement", phrase: "cadence" },
    Sample { stem: "zipper-bass", preset: "Zipper Bass", phrase: "acid" },
    Sample { stem: "ping-pong", preset: "Ping Pong", phrase: "arp" },
    Sample { stem: "marble-drop", preset: "Marble Drop", phrase: "spell" },
    Sample { stem: "steel-rain", preset: "Steel Rain", phrase: "chords" },
    Sample { stem: "tom-rebound", preset: "Tom Rebound", phrase: "bass" },
    Sample { stem: "superball", preset: "Superball", phrase: "lead" },
    Sample { stem: "loose-change", preset: "Loose Change", phrase: "count" },
    Sample { stem: "hand-patter", preset: "Hand Patter", phrase: "beat" },
    Sample { stem: "icicle-keys", preset: "Icicle Keys", phrase: "nocturne" },
    Sample { stem: "moon-bounce", preset: "Moon Bounce", phrase: "drone" },
    Sample { stem: "popcorn", preset: "Popcorn", phrase: "arp" },
    Sample { stem: "sierpinski", preset: "Sierpinski", phrase: "solo" },
    Sample { stem: "rule-30-organ", preset: "Rule 30 Organ", phrase: "chords" },
    Sample { stem: "traffic", preset: "Traffic", phrase: "arp" },
    Sample { stem: "glider-bass", preset: "Glider Bass", phrase: "bass" },
    Sample { stem: "mutant-haze", preset: "Mutant Haze", phrase: "drone" },
    Sample { stem: "cell-bells", preset: "Cell Bells", phrase: "spell" },
    Sample { stem: "rule-54-lead", preset: "Rule 54 Lead", phrase: "lead" },
    Sample { stem: "cluster-cells", preset: "Cluster Cells", phrase: "pedal" },
    Sample { stem: "blip-grid", preset: "Blip Grid", phrase: "count" },
    Sample { stem: "bit-storm", preset: "Bit Storm", phrase: "hits" },
    Sample { stem: "tight-drum", preset: "Tight Drum", phrase: "hits" },
    Sample { stem: "talking-skin", preset: "Talking Skin", phrase: "bass" },
    Sample { stem: "sheet-metal", preset: "Sheet Metal", phrase: "hits" },
    Sample { stem: "glass-plate", preset: "Glass Plate", phrase: "drone" },
    Sample { stem: "mallet-mesh", preset: "Mallet Mesh", phrase: "chords" },
    Sample { stem: "oil-drum", preset: "Oil Drum", phrase: "arp" },
    Sample { stem: "skin-kit", preset: "Skin Kit", phrase: "beat" },
    Sample { stem: "brushed-steel", preset: "Brushed Steel", phrase: "rub" },
    Sample { stem: "block-tones", preset: "Block Tones", phrase: "steps" },
    Sample { stem: "thump-bass", preset: "Thump Bass", phrase: "funk" },
    Sample { stem: "open-strings", preset: "Open Strings", phrase: "chords" },
    Sample { stem: "tanpura", preset: "Tanpura", phrase: "drone" },
    Sample { stem: "pedal-down", preset: "Pedal Down", phrase: "arp" },
    Sample { stem: "rub", preset: "Rub", phrase: "rub" },
    Sample { stem: "steel-bass", preset: "Steel Bass", phrase: "bass" },
    Sample { stem: "halo-strings", preset: "Halo Strings", phrase: "swell" },
    Sample { stem: "iron-chimes", preset: "Iron Chimes", phrase: "pedal" },
    Sample { stem: "snap-wire", preset: "Snap Wire", phrase: "funk" },
    Sample { stem: "rosin", preset: "Rosin", phrase: "bowing" },
    Sample { stem: "bridge-buzz", preset: "Bridge Buzz", phrase: "meend" },
    Sample { stem: "monsoon", preset: "Monsoon", phrase: "chords" },
    Sample { stem: "howl", preset: "Howl", phrase: "lead" },
    Sample { stem: "tin-roof", preset: "Tin Roof", phrase: "arp" },
    Sample { stem: "far-front", preset: "Far Front", phrase: "drone" },
    Sample { stem: "gale-bass", preset: "Gale Bass", phrase: "bass" },
    Sample { stem: "hail-shower", preset: "Hail Shower", phrase: "steps" },
    Sample { stem: "drizzle", preset: "Drizzle", phrase: "waltz" },
    Sample { stem: "twister", preset: "Twister", phrase: "drone" },
    Sample { stem: "thunderclap", preset: "Thunderclap", phrase: "dynamics" },
    Sample { stem: "rising-storm", preset: "Rising Storm", phrase: "swell" },
    Sample { stem: "old-cassette", preset: "Old Cassette", phrase: "chords" },
    Sample { stem: "melting-lead", preset: "Melting Lead", phrase: "lead" },
    Sample { stem: "dub-plate", preset: "Dub Plate", phrase: "bass" },
    Sample { stem: "burial", preset: "Burial", phrase: "drone" },
    Sample { stem: "tape-bells", preset: "Tape Bells", phrase: "arp" },
    Sample { stem: "warped-pad", preset: "Warped Pad", phrase: "chords" },
    Sample { stem: "reel-pluck", preset: "Reel Pluck", phrase: "arp" },
    Sample { stem: "worn-sub", preset: "Worn Sub", phrase: "acid" },
    Sample { stem: "power-cut", preset: "Power Cut", phrase: "hits" },
    Sample { stem: "thrift-organ", preset: "Thrift Organ", phrase: "comp" },
    Sample { stem: "gathering", preset: "Gathering", phrase: "chords" },
    Sample { stem: "fireflies", preset: "Fireflies", phrase: "drone" },
    Sample { stem: "restless", preset: "Restless", phrase: "chords" },
    Sample { stem: "snap-lead", preset: "Snap Lead", phrase: "lead" },
    Sample { stem: "huddle-bass", preset: "Huddle Bass", phrase: "bass" },
    Sample { stem: "slow-accord", preset: "Slow Accord", phrase: "cadence" },
    Sample { stem: "quick-lock", preset: "Quick Lock", phrase: "arp" },
    Sample { stem: "scatter", preset: "Scatter", phrase: "steps" },
    Sample { stem: "push-pull", preset: "Push Pull", phrase: "solo" },
    Sample { stem: "crowd-brass", preset: "Crowd Brass", phrase: "comp" },
    Sample { stem: "glass-shatter", preset: "Glass Shatter", phrase: "arp" },
    Sample { stem: "broken-lead", preset: "Broken Lead", phrase: "lead" },
    Sample { stem: "chip-choir", preset: "Chip Choir", phrase: "chords" },
    Sample { stem: "skip-bass", preset: "Skip Bass", phrase: "bass" },
    Sample { stem: "data-rain", preset: "Data Rain", phrase: "drone" },
    Sample { stem: "glitch-drums", preset: "Glitch Drums", phrase: "beat" },
    Sample { stem: "rewind-pad", preset: "Rewind Pad", phrase: "chords" },
    Sample { stem: "stutter-lead", preset: "Stutter Lead", phrase: "riff" },
    Sample { stem: "crunch-keys", preset: "Crunch Keys", phrase: "split" },
    Sample { stem: "dead-pixel", preset: "Dead Pixel", phrase: "solo" },
    Sample { stem: "cave-drip", preset: "Cave Drip", phrase: "arp" },
    Sample { stem: "brook", preset: "Brook", phrase: "chords" },
    Sample { stem: "plink-keys", preset: "Plink Keys", phrase: "lead" },
    Sample { stem: "bubble-bass", preset: "Bubble Bass", phrase: "bass" },
    Sample { stem: "kettle", preset: "Kettle", phrase: "drone" },
    Sample { stem: "water-drum", preset: "Water Drum", phrase: "hits" },
    Sample { stem: "dew-keys", preset: "Dew Keys", phrase: "nocturne" },
    Sample { stem: "faucet", preset: "Faucet", phrase: "breaths" },
    Sample { stem: "sonar-ping", preset: "Sonar Ping", phrase: "spell" },
    Sample { stem: "rain-garden", preset: "Rain Garden", phrase: "rub" },
    Sample { stem: "breath-flute", preset: "Breath Flute", phrase: "lead" },
    Sample { stem: "fog-pad", preset: "Fog Pad", phrase: "chords" },
    Sample { stem: "spotlight", preset: "Spotlight", phrase: "chords" },
    Sample { stem: "tide", preset: "Tide", phrase: "drone" },
    Sample { stem: "steam-bass", preset: "Steam Bass", phrase: "bass" },
    Sample { stem: "mist-organ", preset: "Mist Organ", phrase: "comp" },
    Sample { stem: "whisper-choir", preset: "Whisper Choir", phrase: "cadence" },
    Sample { stem: "air-pluck", preset: "Air Pluck", phrase: "funk" },
    Sample { stem: "static-bloom", preset: "Static Bloom", phrase: "swell" },
    Sample { stem: "ghost-whistle", preset: "Ghost Whistle", phrase: "swoop" },
    Sample { stem: "prime-bells", preset: "Prime Bells", phrase: "arp" },
    Sample { stem: "golden-gong", preset: "Golden Gong", phrase: "hits" },
    Sample { stem: "root-drone", preset: "Root Drone", phrase: "drone" },
    Sample { stem: "fibonacci-pad", preset: "Fibonacci Pad", phrase: "chords" },
    Sample { stem: "series-morph", preset: "Series Morph", phrase: "chords" },
    Sample { stem: "odd-bass", preset: "Odd Bass", phrase: "bass" },
    Sample { stem: "bronze-keys", preset: "Bronze Keys", phrase: "steps" },
    Sample { stem: "glint-lead", preset: "Glint Lead", phrase: "lead" },
    Sample { stem: "stepped-chimes", preset: "Stepped Chimes", phrase: "drone" },
    Sample { stem: "prime-blocks", preset: "Prime Blocks", phrase: "count" },
    Sample { stem: "orbit-pad", preset: "Orbit Pad", phrase: "chords" },
    Sample { stem: "binaural-drone", preset: "Binaural Drone", phrase: "drone" },
    Sample { stem: "helix-lead", preset: "Helix Lead", phrase: "lead" },
    Sample { stem: "pendulum", preset: "Pendulum", phrase: "chords" },
    Sample { stem: "spiral-stair", preset: "Spiral Stair", phrase: "arp" },
    Sample { stem: "turning-bass", preset: "Turning Bass", phrase: "bass" },
    Sample { stem: "spin-pluck", preset: "Spin Pluck", phrase: "arp" },
    Sample { stem: "sway-pad", preset: "Sway Pad", phrase: "chords" },
    Sample { stem: "rotor-organ", preset: "Rotor Organ", phrase: "comp" },
    Sample { stem: "vortex", preset: "Vortex", phrase: "swoop" },
    Sample { stem: "hold-note", preset: "Hold Note", phrase: "riff" },
    Sample { stem: "fifth-wail", preset: "Fifth Wail", phrase: "riff" },
    Sample { stem: "amp-wall", preset: "Amp Wall", phrase: "chords" },
    Sample { stem: "clean-swell", preset: "Clean Swell", phrase: "drone" },
    Sample { stem: "walk-up", preset: "Walk Up", phrase: "drone" },
    Sample { stem: "fuzz-bass", preset: "Fuzz Bass", phrase: "bass" },
    Sample { stem: "clean-funk", preset: "Clean Funk", phrase: "funk" },
    Sample { stem: "high-scream", preset: "High Scream", phrase: "riff" },
    Sample { stem: "overtone-wash", preset: "Overtone Wash", phrase: "chords" },
    Sample { stem: "crunch-stabs", preset: "Crunch Stabs", phrase: "comp" },
    Sample { stem: "pure-choir", preset: "Pure Choir", phrase: "chords" },
    Sample { stem: "still-organ", preset: "Still Organ", phrase: "cadence" },
    Sample { stem: "slow-settle", preset: "Slow Settle", phrase: "cadence" },
    Sample { stem: "blue-seventh", preset: "Blue Seventh", phrase: "chords" },
    Sample { stem: "fifths-drone", preset: "Fifths Drone", phrase: "drone" },
    Sample { stem: "pure-strings", preset: "Pure Strings", phrase: "swell" },
    Sample { stem: "clear-keys", preset: "Clear Keys", phrase: "cadence" },
    Sample { stem: "calm-brass", preset: "Calm Brass", phrase: "comp" },
    Sample { stem: "temper-sway", preset: "Temper Sway", phrase: "rub" },
    Sample { stem: "warm-ratios", preset: "Warm Ratios", phrase: "chords" },
    Sample { stem: "summer-field", preset: "Summer Field", phrase: "drone" },
    Sample { stem: "night-cricket", preset: "Night Cricket", phrase: "lead" },
    Sample { stem: "tick-tock", preset: "Tick Tock", phrase: "arp" },
    Sample { stem: "rattle-bass", preset: "Rattle Bass", phrase: "bass" },
    Sample { stem: "cicada-choir", preset: "Cicada Choir", phrase: "chords" },
    Sample { stem: "seed-pod", preset: "Seed Pod", phrase: "steps" },
    Sample { stem: "hornet-lead", preset: "Hornet Lead", phrase: "lead" },
    Sample { stem: "meadow-night", preset: "Meadow Night", phrase: "drone" },
    Sample { stem: "wing-organ", preset: "Wing Organ", phrase: "cadence" },
    Sample { stem: "chirp-pulse", preset: "Chirp Pulse", phrase: "chords" },
    Sample { stem: "morning-field", preset: "Morning Field", phrase: "drone" },
    Sample { stem: "cluster-hum", preset: "Cluster Hum", phrase: "drone" },
    Sample { stem: "copper-sky", preset: "Copper Sky", phrase: "drone" },
    Sample { stem: "shortwave", preset: "Shortwave", phrase: "drone" },
    Sample { stem: "low-siren", preset: "Low Siren", phrase: "bass" },
    Sample { stem: "sun-lead", preset: "Sun Lead", phrase: "lead" },
    Sample { stem: "grit-bass", preset: "Grit Bass", phrase: "acid" },
    Sample { stem: "dusk-chord", preset: "Dusk Chord", phrase: "solo" },
    Sample { stem: "static-ticks", preset: "Static Ticks", phrase: "count" },
    Sample { stem: "wire-lead", preset: "Wire Lead", phrase: "swoop" },
    Sample { stem: "flare-pluck", preset: "Flare Pluck", phrase: "arp" },
    Sample { stem: "concert-stage", preset: "Concert Stage", phrase: "dynamics" },
    Sample { stem: "recital-hall", preset: "Recital Hall", phrase: "pedal" },
    Sample { stem: "studio-close", preset: "Studio Close", phrase: "chords" },
    Sample { stem: "parlour-grand", preset: "Parlour Grand", phrase: "waltz" },
    Sample { stem: "home-upright", preset: "Home Upright", phrase: "pedal" },
    Sample { stem: "felt-night", preset: "Felt Night", phrase: "nocturne" },
    Sample { stem: "saloon-upright", preset: "Saloon Upright", phrase: "waltz" },
    Sample { stem: "thunder-grand", preset: "Thunder Grand", phrase: "hits" },
    Sample { stem: "far-hall", preset: "Far Hall", phrase: "pedal" },
    Sample { stem: "even-grand", preset: "Even Grand", phrase: "cadence" },
    Sample { stem: "club-parlour", preset: "Club Parlour", phrase: "comp" },
    Sample { stem: "walnut-bass", preset: "Walnut Bass", phrase: "bass" },
    Sample { stem: "thumb-funk", preset: "Thumb Funk", phrase: "funk" },
    Sample { stem: "singing-lead", preset: "Singing Lead", phrase: "lead" },
    Sample { stem: "brass-section", preset: "Brass Section", phrase: "chords" },
    Sample { stem: "breathing-poly", preset: "Breathing Poly", phrase: "swell" },
    Sample { stem: "overdriven-organ", preset: "Overdriven Organ", phrase: "comp" },
    Sample { stem: "round-sub", preset: "Round Sub", phrase: "hits" },
    Sample { stem: "poly-pluck", preset: "Poly Pluck", phrase: "arp" },
    Sample { stem: "ladder-ping", preset: "Ladder Ping", phrase: "steps" },
    Sample { stem: "old-strings", preset: "Old Strings", phrase: "chords" },
    Sample { stem: "parallel-fifths", preset: "Parallel Fifths", phrase: "riff" },
    Sample { stem: "bass-pad", preset: "Bass + Pad", phrase: "split" },
    Sample { stem: "velocity-keys", preset: "Velocity Keys", phrase: "dynamics" },
];

/// Play `phrase` through a fresh engine with `preset`, offline. Returns (left, right).
fn render(preset: &Preset, phrase: &str) -> (Vec<f32>, Vec<f32>) {
    let events = demo::phrase(phrase).expect("known phrase");
    render_events(preset, &events, demo::tempo(phrase), demo::length(&events))
}

/// Timed events through a sound for `seconds`, at `tempo` (synced LFOs follow it, as
/// they would a host's).
fn render_events(preset: &Preset, events: &[demo::Timed], tempo: f32, seconds: f32) -> (Vec<f32>, Vec<f32>) {
    let n = (seconds * SR) as usize;
    let mut engine = Engine::new(SR, BLOCK, None, Arc::new(Meters::default()), None);
    let mut settings = preset.settings();
    settings.tempo = tempo;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    let mut block_events = Vec::with_capacity(MAX_EVENTS);
    let mut next = 0;
    let mut start = 0;
    while start < n {
        let len = BLOCK.min(n - start);
        block_events.clear();
        while next < events.len() && ((events[next].0 * SR) as usize) < start + len {
            let t = ((events[next].0 * SR) as usize).saturating_sub(start);
            block_events.push(Event::new(t as u32, events[next].1));
            next += 1;
        }
        engine.process(&block_events, &mut l[start..start + len], &mut r[start..start + len], &settings, false);
        start += len;
    }
    (l, r)
}

/// Render one clip: MP3 (or WAV) plus a spectrogram picture. Returns the audio file's name.
fn clip(out: &Path, stem: &str, preset: &Preset, phrase: &str, size: (usize, usize), kbps: u32) -> String {
    let (l, r) = render(preset, phrase);
    write_clip(out, stem, l, r, size, kbps)
}

/// Normalize, then write the MP3 (or WAV) and the spectrogram picture.
fn write_clip(out: &Path, stem: &str, mut l: Vec<f32>, mut r: Vec<f32>, (w, h): (usize, usize), kbps: u32) -> String {
    finish(&mut l, &mut r);
    let mono: Vec<f32> = l.iter().zip(&r).map(|(a, b)| 0.5 * (a + b)).collect();
    spectrogram_png(&out.join(format!("{stem}.png")), &mono, w, h);
    let wav = out.join(format!("{stem}.wav"));
    write_wav(&wav, &l, &r);
    if to_mp3_at(&wav, &out.join(format!("{stem}.mp3")), kbps) {
        let _ = std::fs::remove_file(&wav);
        format!("{stem}.mp3")
    } else {
        format!("{stem}.wav")
    }
}

fn find(presets: &[Preset], name: &str) -> Preset {
    presets.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("no factory preset '{name}'")).clone()
}

/// Every factory preset has at least one README sample.
fn check_coverage(presets: &[Preset]) {
    for p in presets {
        assert!(SAMPLES.iter().any(|s| s.preset == p.name), "no demo sample for preset {}", p.name);
    }
}

/// What the manual's generated tables need, as JSON: every parameter (part params
/// once, as part 1), every engine with its macros, and every factory preset with its
/// sample and engines.
fn manual_data(presets: &[Preset]) -> serde_json::Value {
    use serde_json::json;
    use synthmorph::specs::{self, Group, P};
    let params: Vec<_> = specs::specs()
        .iter()
        .filter(|s| matches!(s.p, P::Global(_) | P::Part(0, _)))
        .map(|s| {
            let group = match s.group {
                Group::Master => "Master",
                Group::Fx => "FX",
                Group::Part(_) => "Part",
                Group::PartMod(_) => "Mod",
            };
            json!({
                "id": s.id.replacen("p1_", "p{n}_", 1),
                "label": s.label,
                "group": group,
                "min": specs::format(s, s.min),
                "max": specs::format(s, s.max),
                "default": specs::format(s, s.default),
                "tip": specs::tip(s.p),
            })
        })
        .collect();
    let engines: Vec<_> = synth_core::EngineKind::ALL
        .iter()
        .filter(|k| !k.hidden())
        .map(|k| {
            let info = k.info();
            let macros: Vec<_> = info
                .macros
                .iter()
                .map(|m| json!({ "id": m.id, "name": m.name, "min": m.format(m.min), "max": m.format(m.max), "default": m.format(m.default), "blurb": m.blurb }))
                .collect();
            json!({ "id": info.id, "name": info.name, "blurb": info.blurb, "macros": macros })
        })
        .collect();
    let presets: Vec<_> = presets
        .iter()
        .map(|p| {
            let s = p.settings();
            let engines: Vec<&str> = s.parts.iter().filter(|x| x.on).map(|x| x.engine.info().name).collect();
            let sample = SAMPLES.iter().find(|x| x.preset == p.name).expect("every preset has a sample");
            json!({ "name": p.name, "engines": engines, "stem": sample.stem, "phrase": sample.phrase })
        })
        .collect();
    json!({ "version": env!("CARGO_PKG_VERSION"), "params": params, "engines": engines, "presets": presets })
}

/// Every factory preset on every phrase, and docs/SAMPLES.md listing them.
fn gallery(presets: &[Preset]) {
    let out = PathBuf::from("docs/media/gallery");
    std::fs::create_dir_all(&out).expect("create output dir");
    let mut md = String::from(
        "# Sample gallery\n\n\
         Every factory preset playing every demo phrase, through the real engine. Click a picture to listen. \
         Regenerate with `cargo run --release -p synthmorph_demos -- --gallery`.\n\n",
    );
    md.push_str(&format!("| Preset | {} |\n|---|{}\n", demo::PHRASES.join(" | "), "---|".repeat(demo::PHRASES.len())));
    for p in presets {
        md.push_str(&format!("| **{}** |", p.name));
        for phrase in demo::PHRASES {
            let stem = format!("{}-{phrase}", slug(&p.name));
            let audio = clip(&out, &stem, p, phrase, (GALLERY_W, GALLERY_H), 128);
            println!("{}", out.join(&audio).display());
            md.push_str(&format!(" [<img src=\"media/gallery/{stem}.png\" width=\"200\">](media/gallery/{audio}) |"));
        }
        md.push('\n');
    }
    std::fs::write("docs/SAMPLES.md", md).expect("write docs/SAMPLES.md");
    println!("docs/SAMPLES.md");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let presets = factory();
    check_coverage(&presets);
    match args.first().map(String::as_str) {
        Some("--gallery") => {
            gallery(&presets);
            return;
        }
        Some("--manual-data") => {
            let path = args.get(1).expect("--manual-data PATH");
            std::fs::write(path, manual_data(&presets).to_string()).expect("write manual data");
            println!("{path}");
            return;
        }
        Some("--only") => {
            // the samples of the named presets only, into docs/media
            let names = &args[1..];
            let out = PathBuf::from("docs/media");
            for s in SAMPLES.iter().filter(|s| names.iter().any(|n| n == s.preset)) {
                let audio = clip(&out, s.stem, &find(&presets, s.preset), s.phrase, (IMG_W, IMG_H), 160);
                println!("{}", out.join(audio).display());
            }
            return;
        }
        Some("--showcase") | Some("--songs") => {
            let out = PathBuf::from(args.get(1).expect("--showcase DIR [NAME…]"));
            std::fs::create_dir_all(&out).expect("create output dir");
            let ok = if args[0] == "--showcase" { showcase_pieces(&out, &args[2..], &presets) } else { showcase_songs(&out, &args[2..]) };
            if !ok {
                std::process::exit(1);
            }
            return;
        }
        Some(flag) if flag.starts_with('-') => {
            eprintln!("usage: render_demos [OUT_DIR] | --gallery | --manual-data PATH | --only PRESET... | --showcase DIR [NAME…] | --songs DIR [NAME…]");
            std::process::exit(2);
        }
        _ => {}
    }
    let out = PathBuf::from(args.first().cloned().unwrap_or_else(|| "docs/media".into()));
    std::fs::create_dir_all(&out).expect("create output dir");
    for s in SAMPLES {
        let audio = clip(&out, s.stem, &find(&presets, s.preset), s.phrase, (IMG_W, IMG_H), 160);
        println!("{}", out.join(audio).display());
    }
}

/// Peak in dBFS, and the level of the last 0.25 s against the peak in dB.
fn levels(l: &[f32], r: &[f32]) -> (f32, f32) {
    let peak = l.iter().chain(r.iter()).fold(0.0f32, |m, x| m.max(x.abs()));
    let tail = (0.25 * SR) as usize;
    let n = l.len();
    let e: f32 = l[n - tail..].iter().chain(&r[n - tail..]).map(|x| x * x).sum::<f32>() / (2 * tail) as f32;
    (20.0 * peak.max(1e-9).log10(), 10.0 * e.max(1e-18).log10() - 20.0 * peak.max(1e-9).log10())
}

/// Check one showcase clip; prints a line and returns false if it fails.
fn check_clip(name: &str, style: &str, l: &[f32], r: &[f32]) -> bool {
    let (peak, tail) = levels(l, r);
    let silent = peak < -50.0;
    let over = peak > 0.0;
    let ringing = tail > -40.0;
    let flag = if silent { "  SILENT" } else if over { "  OVER 0 dBFS" } else if ringing { "  (still ringing at the end)" } else { "" };
    println!("{name}: {style} · peak {peak:.1} dBFS · tail {tail:.0} dB{flag}");
    !(silent || over)
}

/// Each named preset's (or every preset's) 15 s showcase piece, into `out`.
fn showcase_pieces(out: &Path, names: &[String], presets: &[Preset]) -> bool {
    let mut ok = true;
    for p in presets.iter().filter(|p| names.is_empty() || names.contains(&p.name)) {
        let Some(e) = showcase::entry(&p.name) else {
            println!("{}: NO SHOWCASE ENTRY", p.name);
            ok = false;
            continue;
        };
        let t = showcase::piece(e);
        let (l, r) = render_events(p, &t.events, t.tempo, showcase::SLOT);
        ok &= check_clip(&p.name, &t.style, &l, &r);
        write_clip(out, &slug(&p.name), l, r, (IMG_W, IMG_H), 128);
    }
    ok
}

/// Each named (or every) showcase song, into `out`.
fn showcase_songs(out: &Path, names: &[String]) -> bool {
    let mut ok = true;
    for s in showcase::songs().into_iter().filter(|s| names.is_empty() || names.iter().any(|n| n == s.name)) {
        let preset = showcase::song_preset(&s);
        let (l, r) = render_events(&preset, &s.events, s.tempo, showcase::SONG_SLOT);
        ok &= check_clip(s.name, s.style, &l, &r);
        write_clip(out, &slug(s.name), l, r, (IMG_W, IMG_H), 160);
    }
    ok
}

/// Peak-normalize both channels to -1 dBFS, and fade out the last 0.4 s.
fn finish(l: &mut [f32], r: &mut [f32]) {
    let peak = l.iter().chain(r.iter()).fold(1e-9f32, |m, x| m.max(x.abs()));
    let g = 10f32.powf(-1.0 / 20.0) / peak;
    let fade = (0.4 * SR) as usize;
    let n = l.len();
    for i in 0..n {
        let f = ((n - i) as f32 / fade as f32).min(1.0);
        l[i] *= g * f;
        r[i] *= g * f;
    }
}

fn write_wav(path: &Path, l: &[f32], r: &[f32]) {
    let spec = hound::WavSpec { channels: 2, sample_rate: SR as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).expect("create wav");
    for (a, b) in l.iter().zip(r) {
        w.write_sample((a.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
        w.write_sample((b.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
    }
    w.finalize().unwrap();
}

fn to_mp3_at(wav: &Path, mp3: &Path, kbps: u32) -> bool {
    let rate = kbps.to_string();
    let quiet = || std::process::Stdio::null();
    let lame = std::process::Command::new("lame")
        .args(["--silent", "-b", rate.as_str()])
        .arg(wav)
        .arg(mp3)
        .stderr(quiet())
        .status();
    if lame.map(|s| s.success()).unwrap_or(false) {
        return true;
    }
    std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(wav)
        .args(["-codec:a", "libmp3lame", "-b:a", &format!("{kbps}k")])
        .arg(mp3)
        .stderr(quiet())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// A log-frequency spectrogram of `x` in the app's Magma palette.
fn spectrogram_png(path: &Path, x: &[f32], img_w: usize, img_h: usize) {
    let n = 2048;
    let mut planner = RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n);
    let window: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / n as f32).cos()).collect();
    let gain = window.iter().sum::<f32>() / 2.0;
    let mut buf = fft.make_input_vec();
    let mut spec = fft.make_output_vec();
    let lut = Palette::Magma.lut();
    let hop = x.len().saturating_sub(n) as f32 / (img_w - 1) as f32;
    let hz_to_bin = n as f32 / SR;
    let mut img = vec![0u8; img_w * img_h * 3];
    for col in 0..img_w {
        let start = (col as f32 * hop) as usize;
        for (i, b) in buf.iter_mut().enumerate() {
            *b = x.get(start + i).copied().unwrap_or(0.0) * window[i];
        }
        fft.process(&mut buf, &mut spec).unwrap();
        for row in 0..img_h {
            // each row covers a log-spaced band; take its loudest bin (at least one)
            let f0 = MIN_HZ * (MAX_HZ / MIN_HZ).powf(row as f32 / img_h as f32);
            let f1 = MIN_HZ * (MAX_HZ / MIN_HZ).powf((row + 1) as f32 / img_h as f32);
            let (b0, b1) = ((f0 * hz_to_bin) as usize, ((f1 * hz_to_bin) as usize).max((f0 * hz_to_bin) as usize + 1));
            let m = spec[b0..b1.min(spec.len())].iter().map(|c| c.norm()).fold(0.0f32, f32::max);
            let db = 20.0 * (m / gain).max(1e-9).log10();
            let idx = (((db - DB_FLOOR) / -DB_FLOOR).clamp(0.0, 1.0) * 255.0) as usize;
            let c = lut[idx];
            let at = ((img_h - 1 - row) * img_w + col) * 3;
            img[at..at + 3].copy_from_slice(&[c.r(), c.g(), c.b()]);
        }
    }
    let file = std::fs::File::create(path).expect("create png");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), img_w as u32, img_h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&img).unwrap();
}

/// A file-name slug: "Déjà Vu" -> "deja-vu", "Sample & Hold" -> "sample-hold".
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à' | 'á' | 'â' | 'ä' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_has_a_sample_and_every_sample_a_preset() {
        let presets = factory();
        check_coverage(&presets);
        for s in SAMPLES {
            find(&presets, s.preset);
            assert!(demo::phrase(s.phrase).is_some(), "{}", s.phrase);
        }
    }

    #[test]
    fn a_rendered_phrase_is_audible_and_finite() {
        let (l, r) = render(&Preset::init("Init"), "chords");
        assert!(l.iter().chain(&r).all(|x| x.is_finite()));
        let peak = l.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(peak > 0.05 && peak < 1.5, "peak {peak}");
    }

    #[test]
    fn slugs_are_file_safe() {
        assert_eq!(slug("Soft Organ"), "soft-organ");
        assert_eq!(slug("Déjà Vu"), "deja-vu");
    }
}
