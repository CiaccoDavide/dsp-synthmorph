# Instrument: Just

## Identity
- **Engine id** (lowercase, stable, never renamed): `just`
- **Display name** (short, for chips): `Just`
- **One-line blurb** (shown as a tooltip): "Adaptive just intonation: held notes glide into pure ratios with each other, so chords stop beating"

## The sound
A clean oscillator per voice (sine to saw), but the chord tunes itself. When you hold a chord, every note glides by a few cents toward a pure ratio with the others: thirds 14 cents flat, minor thirds 16 sharp, fifths 2 sharp. The beating of equal temperament disappears and the chord goes still and glassy, like a good barbershop quartet or a string section that listens.
- **Strength** blends from equal temperament (0) to fully just (1).
- **Retune** sets how fast notes slide into tune: instant, a quick settle, or an audible slow bend into place.
- **What it's for:** pads, organs, choirs, drones, and slow chord progressions where the purity is the point. A teaching tool, too: on the spectrogram you can see the harmonics of different notes line up.
- **Must never sound like:** a detuned synth, or a chord that slowly drifts flat over a progression. The tuning is always measured from equal temperament, never from the last retuned pitch, so it never drifts.

## How it works
- **The oscillator:** Timbre crossfades sine (0), triangle (0.5) and saw (1) (polyBLEP, from `dsp::blep`), then Tone (an SVF low-pass). Each voice plays `note_hz(ctx.note + offset/100)`, where `offset` is its retune in cents.
- **Interval table** (`const`), cents from equal temperament for each interval class above the reference:

  | Interval | 0 | m2 | M2 | m3 | M3 | P4 | TT | P5 | m6 | M6 | m7 | M7 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
  | 5-limit ratio | 1/1 | 16/15 | 9/8 | 6/5 | 5/4 | 4/3 | 45/32 | 3/2 | 8/5 | 5/3 | 9/5 | 15/8 |
  | cents | 0 | +11.73 | +3.91 | +15.64 | −13.69 | −1.96 | −9.78 | +1.96 | +13.69 | −15.64 | +17.60 | −11.73 |

  The 7-limit table is the same except the tritone (7/5, −17.49) and the minor seventh (7/4, −31.17).
- **Reference:** which note stays at equal temperament, the one the others are measured from:
  - **Lowest:** the lowest held note.
  - **Root:** the most likely chord root. Each held pitch class is tried as a root and scored by the intervals of the others above it (P5 3, M3 2, m3 2, m7 1, M7 1, M2 0.5, from a `const` table). The highest score wins; a tie goes to the lowest note. So C/E (E–G–C) tunes from C, not E.
  - **Key:** a fixed tonic (the Key macro). Every note tunes from its interval to the key, whatever else is held. This is static just intonation, with no chord analysis.
- **The target:** `offset = Strength × table[(key − reference) mod 12]`, in cents. Because the reference itself stays at equal temperament, every offset is measured from equal temperament: no comma drift over any progression. The price: a common tone held across a chord change can move by up to about 30 cents (more with 7-limit sevenths), which Retune glides.
- **Retune:** each voice's offset approaches its target as a one-pole with time constant Retune, per render call, ramped across the call. A new note starts at its target, so attacks are always in tune; only held notes glide.
- **Cross-voice state** (one engine owns all of the part's voices):
  - **The chord** is a snapshot: the keys of the held slots (`round(ctx.note)` at `start`), and the reference and each slot's target computed from them. Each voice reads only the snapshot and its own offset, never another voice's live state.
  - **The snapshot is rebuilt only between render chunks:** in `start` and in `release`, which the part calls on events, between chunks. Every voice reads the same snapshot through a chunk, so the order in which voices render can't change the result.
  - **Stolen voices get no `release`.** So the engine keeps a sample clock: each slot's start time plus the samples it has rendered, and the clock is the largest of these. A slot that has fallen more than one block behind the clock has stopped sounding: it's a ghost, and is left out of the chord.
  - **Ghosts are dropped at the next rebuild.** Besides `start` and `release`, the engine also rebuilds the snapshot every 1024 samples of its clock. The rebuild takes effect from a fixed clock time, and a voice switches to it at the first piece that starts at or after that time. Pieces start at the same offsets for every voice, so every voice switches at the same sample, whatever the order.
- **Pedal:** a note held by the pedal is still in the chord (the part calls `release` only at pedal-up).
- **Mono and Legato:** there's one voice, so nothing to tune against. Lowest and Root leave it at equal temperament. Key retunes it from its own `round(ctx.note)`, read in `render`, so legato moves (no `start`, D12) retune too.
- **Tuning tables:** the part's scale table is applied before the engine (in `ctx.note`). Just assumes the incoming notes are equal-tempered.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | reference | Reference | Lowest, Root, Key | Root | | choice | which note the chord is tuned from |
| 2 | key | Key | C, C#, D, D#, E, F, F#, G, G#, A, A#, B | C | | choice | the tonic for Key reference |
| 3 | limit | Ratios | 5-limit, 7-limit | 5-limit | | choice | 7-limit makes sevenths and tritones bluesier (7/4, 7/5) |
| 4 | strength | Strength | 0–1 | 1 | % | linear | equal temperament (0) to fully just (1) |
| 5 | retune | Retune | 0.005–2 | 0.15 | s | log | how fast held notes glide into tune |
| 6 | timbre | Timbre | 0–1 | 0.5 | % | linear | sine, triangle, saw |
| 7 | tone | Tone | 200–16000 | 6000 | Hz | log | a low-pass on the oscillator |

## Per-voice behaviour
- **Note start:** the phase resets to 0. The chord snapshot is rebuilt with the new key, and the new voice's offset starts at its target.
- **Note release:** the slot leaves the chord; the others retarget and glide. The part's amp envelope fades the released note (its own offset stays where it was).
- **Velocity:** loudness only (part).
- **Pitch:** follows the keyboard, plus the voice's offset. Pitch bend moves every note together, so the chord stays in tune.

## Polyphony and CPU
- **Typical use:** 4 to 8 voices.
- **Budget:** one oscillator and one SVF per voice. The snapshot rebuild is O(SLOTS × 12) at most every 1024 samples and on events. 16 voices under 2 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Pure Choir | Timbre 0.35, Tone 3 kHz, Root, Retune 0.12 s, slow attack | chords |
| Still Organ | Timbre 0.8, Tone 5 kHz, Root, Retune 0.02 s: an organ without the beating | cadence |
| Slow Settle | Timbre 1, Tone 2.5 kHz, Lowest, Retune 1.2 s: you hear each chord slide into tune | cadence |
| Blue Seventh | Timbre 0.6, Root, 7-limit: barbershop sevenths | chords |
| Fifths Drone | Timbre 0.5, Key A, reverb send | drone |

**New phrase `cadence`:** the comma-pump progression C – Am – Dm – G – C, four voices with common tones held across the changes, 1.2 s a chord, played twice.

## Tests that prove it works
All pitches measured by FFT on the sine Timbre over 1 s, after a 1 s settle, unless stated.
- **One note stays put:** note 69, Lowest or Root: 440 Hz ±1 cent.
- **Major triad:** C4–E4–G4 (60, 64, 67), Lowest, Strength 1: C at equal temperament ±0.5 ct, E at −13.69 ±1 ct, G at +1.96 ±1 ct.
- **The beating stops:** the same triad on the saw Timbre, 4 s held:
  - at Strength 0, the band 1290–1330 Hz (C's 5th harmonic and E's 4th) has two peaks 10.4 ±0.5 Hz apart, and its RMS in 20 ms frames swings by at least 6 dB;
  - at Strength 1 it has one peak, and its RMS swings by less than 1 dB.
- **Strength:** at 0.5, E sits at −6.85 ±1 ct.
- **Root:** E3–G3–C4 (52, 55, 60), Root: C at equal temperament ±0.5 ct, E at −13.69 ±1 ct, G at +1.96 ±1 ct. With Lowest, E is at equal temperament instead.
- **Key:** Key D, F#4 alone: −13.69 ±1 ct. Adding A3 and C5 doesn't move it (±0.1 ct).
- **7-limit:** C4 and B♭4, Lowest: B♭ at −31.17 ±1 ct.
- **Retune:** Retune 0.5 s. Hold A3 alone (equal temperament), then add F3 below (Lowest). A becomes F's major third: its offset is −8.65 ±1 ct (63 %) at 0.5 s after F starts, and −13.69 ±1 ct at 3 s.
- **New notes start in tune:** Retune 2 s, C4 and G4 held, then E4: E's pitch in its first 50 ms is −13.69 ±2 ct.
- **No drift:** 10 rounds of `cadence` (Lowest and Root): the last C chord's three pitches match the first's ±0.1 ct.
- **Render order doesn't matter** (a unit test with the engine alone): a 4-note chord rendered chunk by chunk with voices in ascending slot order, and again in descending order, gives sample-identical output per voice, across a rebuild.
- **Ghosts are dropped:** Voices 2, play C4 and E4, then G4 (which steals C4). Within 100 ms of the steal fading, the chord is E–G: G sits a just minor third above E (+15.64 ±1 ct), not a fifth above C (+1.96).
- **Mono:** Mono mode, Lowest: every note at equal temperament ±0.5 ct. Key C: a legato move from C4 to E4 lands at −13.69 ±1 ct.
- **No clicks:** the retune glides of the `cadence` phrase, rendered with Retune 0.005 s, have no step above the click threshold.
- **Determinism:** two renders of the same phrase are sample-identical.
- **Stability:** every macro at 0 and at 1 stays finite and under 0 dBFS for 10 s.

## Open questions
- Should released notes that are still sounding stay in the chord until they fade? It would keep a ringing tail in tune with the next chord, but the engine can't tell when a release ends (only the sample-clock guess).
- Should Root's scoring take a "last root" bonus, so a chord that could be read two ways (Am7 or C6) keeps the root it had?
- With a non-equal scale table on the part, should Just turn itself off, or tune from the scale's pitches?
