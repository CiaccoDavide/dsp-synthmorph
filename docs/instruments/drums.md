# Instrument: Kit

## Identity
- **Engine id** (lowercase, stable, never renamed): `drums`
- **Display name** (short, for chips): `Kit`
- **One-line blurb** (shown as a tooltip): "Analog-style drum machine: kick, snare, toms, hats, clap and cowbell, one per key"

## The sound
Synthesised analog drums, in the spirit of the Roland TR-808 and TR-909: hip-hop, electro, house and techno kits.
- **Kick:** booming, sine-based, with a pitch drop; it can be long and tonal like an 808 sub or short and punchy like a 909.
- **Snare:** tonal body plus snappy noise.
- **Hats:** metallic, made from six square oscillators.
- **Clap:** noise bursts in a flam.
- **Cowbell:** two squares through a band-pass.

It's for beats. It must never sound like a sample-based acoustic kit, and the hats must not alias into a whistle.

## How it works
**The key picks the drum,** following the General MIDI drum map:

| Key | Drum |
|---|---|
| 36 (C1) | Kick |
| 37 | Rim |
| 38 | Snare |
| 39 | Clap |
| 41, 45, 48 | Toms (low, mid, high) |
| 42 | Closed hat |
| 46 | Open hat |
| 49 | Cymbal |
| 56 | Cowbell |

Other keys map to the nearest drum, so a keyboard player always hears something.

**Each drum is its own small synth with its own envelopes inside the engine.** The part's amp envelope is just a gate; drum presets use sustain 1 and a release of about 2 s, so the engine's decays shape everything.
- **Kick:** a sine with an exponential pitch envelope (from about 4× down to the tuned pitch), a click transient and a `soft_limit` drive.
- **Snare and toms:** two sines with pitch drops, plus band-passed noise (snare only). Snappy sets the noise level.
- **Hats and cymbal:** six non-harmonic squares (the classic ratios), summed through two band-passes and a high-pass. Each has its own decay. The open hat is choked by the closed hat.
- **Clap:** three noise bursts about 10 ms apart, then a reverberant tail, through a band-pass.
- **Cowbell:** two squares (about 540 and 800 Hz) through a band-pass, with a short decay.
- **Choke:** the engine owns all the part's voices, so a closed-hat `start` sets every sounding open hat to a 20 ms decay.
- **Noise:** xorshift noise per voice, seeded per slot.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | kicktune | Kick tune | 30–100 | 50 | Hz | log | the kick's settled pitch |
| 2 | kickdecay | Kick decay | 0.05–3 | 0.5 | s | log | short punch to long 808 boom |
| 3 | kickpunch | Kick punch | 0–1 | 0.5 | % | linear | the pitch sweep depth and the click |
| 4 | kickdrive | Kick drive | 0–1 | 0.2 | % | linear | saturation on the kick |
| 5 | snaretune | Snare tune | 120–400 | 180 | Hz | log | the snare body's pitch |
| 6 | snappy | Snappy | 0–1 | 0.6 | % | linear | the noise "wires" level |
| 7 | snaredecay | Snare decay | 0.05–1 | 0.2 | s | log | how long the snare rings |
| 8 | tomtune | Tom tune | 0.5–2 | 1 | × | log | tunes all three toms together |
| 9 | tomdecay | Tom decay | 0.05–2 | 0.4 | s | log | tom length |
| 10 | hattone | Hat tone | 0.5–2 | 1 | × | log | metallic pitch of hats and cymbal |
| 11 | chdecay | Closed hat | 0.01–0.3 | 0.05 | s | log | closed-hat decay |
| 12 | ohdecay | Open hat | 0.1–2 | 0.5 | s | log | open-hat decay (until choked) |
| 13 | cymdecay | Cymbal | 0.3–5 | 1.5 | s | log | cymbal decay |
| 14 | clapdecay | Clap | 0.05–1 | 0.25 | s | log | the clap's tail |
| 15 | tone | Tone | 0–1 | 0.5 | % | linear | the whole kit: dark to bright |
| 16 | velamt | Vel → tone | 0–1 | 0.5 | % | linear | harder hits are brighter and punchier, not just louder |

## Per-voice behaviour
- **Note start:** the drum is chosen once, from the key (`ctx.note` rounded at `start`, before pitch bend). Its oscillator phases are reset for a punchy, repeatable attack, and its envelopes start.
- **Note release:** ignored: drums are one-shots. The voice ends when its decay is under −90 dB. The engine writes silence and the part's long release then frees it. (Open question: can an engine tell the part it's finished?)
- **Velocity:** loudness (from the part), plus brightness and punch (Vel → tone).
- **Pitch:** fixed per drum. Pitch bend moves the tuned drums (kick, snare, toms) by the bend only, not the key. The Pitch mod destination works the same way.

## Polyphony and CPU
- **Typical use:** 8 to 16 voices. A drum on its own repeats can overlap (rolls).
- **Budget:** hats are the costliest (six squares and three filters). 16 voices under 4 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Boom Kit | Long, low kick, soft snare, slow hats: hip-hop | new: `beat` (2-bar drum pattern) |
| House Kit | Short punchy kick, bright hats, clap | beat |
| Electro Kit | Tight snare, cowbell, toms: electro funk | beat |
| Sub Kick | Kick only, very long and tuned low: a melodic sub | bass |

**New phrase `beat`:**
- on channel 10 (or the part's channel);
- kick, snare, clap, closed and open hats with a choke, a tom fill and a cymbal;
- 2 bars at 110 BPM;
- includes velocity accents.

## Tests that prove it works
- **Key map:** each GM key gives its drum. Keys 36 and 38 have spectral centroids under 150 Hz and over 1 kHz respectively.
- **Kick pitch:** the kick settles to Kick tune ±2 % (FFT over 100–300 ms). Its pitch at 5 ms is at least 2× higher, with Punch at its default.
- **Kick decay:** it's 60 dB down within Kick decay ±20 %.
- **Hats alias-free:** at 48 kHz, closed hat energy below 2 kHz is at least 30 dB under its energy above 6 kHz.
- **Choke:** an open hat followed 100 ms later by a closed hat is down 40 dB within 30 ms of the closed hat's start.
- **Clap flam:** the clap's envelope has three distinct peaks in its first 40 ms.
- **Velocity → tone:** with Vel → tone at 1, the snare's centroid at velocity 1 is higher than at 0.3.
- **Pitch bend:** +2 semitones moves the kick's settled pitch by 2 semitones ±5 cents and doesn't change which drum plays.
- **One-shots:** releasing the key 10 ms after the start doesn't shorten the kick.

## Open questions
- Should the engine be able to tell the part a voice is finished, so one-shots free their slot without a long part release? That would be an engine-API change (a new decision).
- Is the fixed GM map enough, or should keys be assignable (a per-drum key macro)?
- Should each drum have its own output level, or is the per-drum velocity enough? There's no room left for 10 level macros.
