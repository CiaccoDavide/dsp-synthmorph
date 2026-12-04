# Instrument: Fern

## Identity
- **Engine id** (lowercase, stable, never renamed): `fern`
- **Display name** (short, for chips): `Fern`
- **One-line blurb** (shown as a tooltip): "Fractal waveforms: a shape made of smaller copies of itself, down to the finest detail"

## The sound
A waveform that is a fractal: zoom into one cycle and you find smaller copies of the whole shape. In the spectrum that is a family of partials repeated at every scale, each copy quieter than the last.
- **Range:** smooth and organ-like at low Depth. As Depth and Roughness rise it grows a fizzing, crystalline top that is still tied to the note. Non-integer Ratios give bell-like, inharmonic families that repeat up the spectrum. Zoom swept by an LFO gives an endless rise (a Shepard-style tone).
- **What it's for:** keys and pads with an unusual, "grown" brightness, glassy leads, bells, endless risers.
- **Must never sound like:** aliasing. Every partial above Nyquist is silent, never folded. At Depth 1 it must be a plain, clean waveform.
- **On the spectrogram:** the same pattern of lines stacked at every scale, like fronds on a fern.

## How it works
Fern is additive: up to 64 sine partials per voice, so it is alias-free by construction. What's fractal is how the partials' frequencies, levels and phases are computed. There are two modes.
- **Seed:** both modes start from a small polyline, one cycle long (Seed: Arch, Ramp, Zigzag or Steps; `const` points).
- **Fronds** (a Weierstrass-style sum): the seed's first 6 harmonics form the seed spectrum. Generation *n* (0 to Depth − 1) is a copy of it at Ratioⁿ × the note, at a level of gⁿ, where g is set by Roughness (0.05 to 0.95). Twist flips the sign of every other generation. With Ratio 2 or 3 every partial is harmonic and coincident partials are merged. Other Ratios give inharmonic, self-similar clusters.
- **Leaf** (a fractal interpolation function, an IFS that draws the cycle): the cycle is split into Branches equal pieces. Each piece is a copy of the whole cycle, squashed sideways, scaled vertically by dⱼ, and added to the seed's straight line over that piece. |dⱼ| is Roughness (0.05 to 0.95). Twist makes the signs alternate. Depth is how many levels of copies are drawn before the plain seed line is used.
  - The harmonics come straight from the IFS, with no wavetable. If F(ω) is the cycle's Fourier transform, then F(ω) = A(ω) × F(ω / Branches) + B(ω). A sums the dⱼ with phase terms and B is the transform of the line pieces (closed form). Recurse Depth times, and end on the seed polyline's transform.
  - So 64 harmonics cost 64 × Depth × Branches complex multiply-adds, done only when a shape control or the note changes (at most once per render call). The result is the exact spectrum of the drawn cycle, so a high Roughness gives a rough curve (its fractal dimension rises toward 2) without aliasing.
- **Zoom** (Fronds only): slides every generation up by Ratio^Zoom. A generation fades in below the note as the top one fades out (a raised-cosine window over generations), so Zoom 1 sounds exactly like Zoom 0, one generation on. A saw LFO on Zoom rises for ever.
- **Unfurl:** at note start, Depth grows from 1 to its set value over Unfurl, a generation (or level) at a time with cross-fades, like a frond uncurling. On the spectrogram the families appear one by one.
- **Playback:** recursive sine oscillators (a rotation per partial, renormalised once per call, as in Prism). Levels are ramped across each render call. Partials above 0.45 × the sample rate, or under −96 dB, are skipped. The output is normalised by the partials' RMS, so Depth and Roughness change the timbre more than the level.
- **Tone:** a gentle per-partial roll-off above Tone (a one-pole response, applied to the levels for free).
- **Width:** generations (Fronds) or odd and even harmonics (Leaf) are panned apart.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | mode | Mode | Fronds, Leaf | Fronds | | choice | stacked copies of a spectrum, or a cycle drawn from copies of itself |
| 2 | seed | Seed | Arch, Ramp, Zigzag, Steps | Arch | | choice | the simple shape the fractal grows from |
| 3 | depth | Depth | 1–8 | 4 | | int | how many levels of smaller copies: plain to intricate |
| 4 | rough | Roughness | 0–1 | 0.5 | % | linear | how strong each smaller copy is: smooth to fizzing |
| 5 | ratio | Ratio | 1.25–4 | 2 | × | log | Fronds: the frequency step between copies; 2 and 3 stay harmonic, others ring like bells |
| 6 | branches | Branches | 2–5 | 3 | | int | Leaf: how many smaller copies make up the cycle |
| 7 | twist | Twist | 0–1 | 0 | % | linear | flips every other copy upside down: a hollower, more nasal colour |
| 8 | zoom | Zoom | 0–1 | 0 | % | linear | Fronds: slides the copies upward; sweep it with a saw LFO for an endless rise |
| 9 | unfurl | Unfurl | 0.001–10 | 0.001 | s | log | how long the detail takes to grow in at the start of a note |
| 10 | tone | Tone | 500–20000 | 16000 | Hz | log | softens the highest partials |
| 11 | width | Width | 0–1 | 0.4 | % | linear | spreads the copies across the stereo field |

## Per-voice behaviour
- **Note start:** oscillator phases are set from the computed harmonic phases, so the cycle starts as drawn (Leaf) and every note sounds the same at the same settings. Unfurl restarts.
- **Note release:** nothing. The part's amp envelope fades it.
- **Velocity:** loudness only (from the part). Presets route Velocity to Roughness for brighter hard notes.
- **Pitch:** generation 0 (Fronds) or harmonic 1 (Leaf) is at `note_hz(ctx.note)`. Bend and glide move everything together. Leaf recomputes its spectrum only when the shape controls change, not when the pitch does: pitch only scales the frequencies.

## Polyphony and CPU
- **Typical use:** 4 to 8 voices.
- **Budget:** at most 64 recursive sines per voice, like Prism. The Leaf recursion is at most 64 × 8 × 5 complex multiply-adds, and only when a shape control moves. 8 voices of Leaf at Depth 8, with an LFO on Roughness, under 6 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Fiddlehead | Fronds, Arch, Depth 6, Unfurl 3 s: the detail grows in as the note holds | new: `solo` |
| Koch Organ | Leaf, Branches 4, Roughness 0.45, Zigzag: a bright, reedy organ | chords |
| Endless Frond | Fronds, Ratio 2, saw LFO 1 at 0.05 Hz → Zoom: a rise that never ends | drone (shared) |
| Bramble Lead | Leaf, Roughness 0.85, Twist 1, Mono with glide: a rough, buzzing lead | lead |
| Ratio Bells | Fronds, Ratio 2.76, Depth 5, short decay: inharmonic bells | arp |

**New phrase `solo`:** one note (C3, velocity 0.8) held for 8 s, so a single voice's evolution is visible on its own. Shared by Fern and Life: whichever is built first adds it.

## Tests that prove it works
- **Pitch:** Depth 1, Arch, both modes, note 57: the FFT fundamental is 220 Hz ±5 cents.
- **Fronds families:** Ratio 2.5, Depth 4, Seed Arch: peaks sit at 220 × k × 2.5ⁿ Hz ±5 cents (k = 1..3, n = 0..3). The level of each generation's first partial falls by 20 log₁₀ g ±1 dB per generation.
- **Leaf is exact:** for Branches 3, Roughness 0.7 and Depth 6, the first 32 harmonics from the recursion match a brute-force reference ±0.5 dB and ±0.05 rad. The reference iterates the IFS 12 times on a 65 536-point table, then takes a DFT (test-only code).
- **Leaf at Depth 1** equals the seed polyline: harmonics match the polyline's DFT ±0.1 dB.
- **Self-similar families (Leaf):** Branches 3, Twist 0, Roughness 0.9, Depth 8: for k = 8..20, harmonic 3k is 20 log₁₀ |d| ±2 dB below harmonic k.
- **Roughness:** Leaf at Roughness 0.9 has a log-log harmonic slope at least 6 dB/octave shallower than at 0.1.
- **No aliasing:** note 108, Depth 8, Roughness 0.95, both modes: every FFT peak above −80 dB lies on an expected partial below Nyquist.
- **Zoom wraps:** Fronds partial levels at Zoom 0 and Zoom 0.999 match ±0.5 dB. Sweeping Zoom 0 → 1 over 2 s, the 50 ms RMS varies by under 3 dB.
- **Unfurl:** Unfurl 2 s, Depth 6: the top generation is at least 30 dB lower at 0.2 s than at 2.5 s, while generation 0 is within 1 dB.
- **No clicks:** a Depth step from 2 to 8 mid-note, and a jump of Roughness 0 → 1, keep the max sample step under the click threshold.
- **Level:** across Depth 1..8 and Roughness 0..1, the RMS of a held note stays within ±3 dB of Depth 1.
- **Determinism:** the same phrase renders identically twice.

## Open questions
- Zoom does nothing in Leaf mode. Could it pan through the cycle's levels of detail instead (moving between Depth D and D + 1)? That would need a smooth definition.
- Should the seed be drawable (a few points as macros) instead of 4 fixed shapes? It would cost up to 5 macros.
