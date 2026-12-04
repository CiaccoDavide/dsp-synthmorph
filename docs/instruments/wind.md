# Instrument: Breath

## Identity
- **Engine id** (lowercase, stable, never renamed): `wind`
- **Display name** (short, for chips): `Breath`
- **One-line blurb** (shown as a tooltip): "Physical-model wind: flute, clarinet and pan pipe that you blow, with breath noise and overblowing"

## The sound
Blown instruments made by digital waveguides, in the spirit of the physical-modelling synths of the 1990s such as the Yamaha VL1: a tone that has to be blown into life, that speaks with a little chiff, that wavers with the breath, and that cracks into the upper register when pushed.
- **Flute:** airy, pure, with breath noise and a chiff on the attack.
- **Clarinet:** hollow and woody in the low register (odd harmonics), reedy and brighter when blown hard.
- **Pan pipe:** a stopped pipe with a jet: breathy, hollow, with a strong chiff.
- **What it's for:** expressive mono leads, slurred melodies, breathy pads, and sound design at the edge of the model (squeaks, overblown screams).
- **Must never sound like:** a sampled wind with a fixed attack, a sine with noise on top, or a model that whistles out of tune, blows up, or drifts into DC.

## How it works
- **Breath:** the engine's own breath envelope, per voice. At note start it rises from 0 to Breath over Blow-in; at key-up it falls to 0 over Blow-off. Velocity adds a short overshoot at the start (up to +50 % for 30 ms), like a tongued attack. Air adds white noise to the breath, scaled by the breath itself (turbulence).
- **Tongue:** a band-passed noise burst at note start (about 15 ms), scaled by velocity.
- **Flute** (a jet into an open pipe, after the classic waveguide flute):
  - a bore delay line one period long, with a one-pole reflection filter (Bore) and a sign flip at the open end;
  - a jet delay line, Jet ratio × the bore length (about 0.32 by default), carrying breath + feedback from the bore;
  - the jet nonlinearity x − x³, then into the bore. Lip offsets the jet (focused to breathy).
- **Clarinet** (a reed on a closed–open bore):
  - a bore delay line half a period long, with the reflection filter and a sign flip at the bell;
  - a reed table: the reflection coefficient is `offset + slope × Δp`, clamped to −1..1, where Δp is the bore pressure minus the breath. Lip sets the slope: a soft reed (warm) to a stiff reed (buzzy).
  - The closed–open bore gives the odd harmonics in the low register for free.
- **Pan pipe:** the flute's jet on a stopped pipe (no sign flip at the far end, half the length), so odd harmonics and more chiff.
- **Overblow:** pushes the model toward its upper register. For the flute and pan pipe it shortens the jet ratio; for the clarinet it opens a small register vent (a leak at a third of the bore). Past a threshold the note jumps: an octave for the flute, a twelfth for the clarinet. Very high Breath also pushes the flute over, as on a real flute.
- **Tuning:** the length of each delay line has the phase delay of its reflection filter subtracted, with a Thiran all-pass for the fraction, so the note is in tune at the default breath. The model still bends a few cents with breath, as real winds do.
- **Output:** a DC blocker, then `dsp::soft_limit`. All filter states are flushed (`dsp::flush`).
- **Expression comes from the matrix (D26):** the engine never reads pressure, wheel or brightness. Presets route Pressure → Breath (adding to the macro), Wheel → Overblow, and LFO 1 → Breath for a flute's breath vibrato. The Breath macro alone always makes a sound, so keyboards without aftertouch still play.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | model | Model | Flute, Clarinet, Pan pipe | Flute | | choice | which instrument is blown |
| 2 | breath | Breath | 0–1 | 0.6 | % | linear | how hard you blow: too little only gives air, a lot gets loud and bright |
| 3 | blowin | Blow-in | 0.005–1 | 0.04 | s | log | how fast the breath rises when a note starts |
| 4 | blowoff | Blow-off | 0.01–1 | 0.08 | s | log | how fast the breath stops after key-up |
| 5 | air | Air | 0–1 | 0.2 | % | linear | breath noise in the tone |
| 6 | tongue | Tongue | 0–1 | 0.3 | % | linear | the chiff at the start of each note |
| 7 | lip | Lip | 0–1 | 0.5 | % | linear | flute: focused to breathy; clarinet: soft reed to stiff reed |
| 8 | overblow | Overblow | 0–1 | 0 | % | linear | pushes toward the upper register, until the note jumps |
| 9 | bore | Bore | 0–1 | 0.5 | % | linear | the pipe's end: dark and soft to bright and open |

## Per-voice behaviour
- **Note start:** the delay lines are cleared and the breath envelope starts from 0. The tone builds up from the breath and the noise, so the first few periods are unstable, as in a real instrument. It never clicks, because the breath rises over at least 5 ms. The Model is read here only: changing it while a note sounds takes effect from the next note.
- **Legato moves (D12):** the delay lengths glide to the new note per render call, ramped, without a new attack. The breath keeps going, so slurs sound like a player changing fingers. Wind presets use Legato with a short glide.
- **Note release:** `release` starts Blow-off. The bore rings out for a few periods after the breath stops. The part's amp envelope uses sustain 1 and a release of at least Blow-off + 0.1 s.
- **Velocity:** besides loudness, it sets the Tongue burst and the breath overshoot: a harder note has a harder attack.
- **Pitch:** follows the keyboard. Overblow and very high Breath can make it jump to an upper register; that is the instrument, not a bug.

## Polyphony and CPU
- **Typical use:** 1 voice (Legato) for leads, up to 8 for breathy pads.
- **Budget:** two delay lines, a few one-poles and a nonlinearity per voice: about as cheap as Strand. Aim for 8 voices under 2 % of one M2 core at 48 kHz.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Concert Flute | Flute, Air 0.25, Tongue 0.3, Legato, LFO 1 → Breath (5 Hz, small), Pressure → Breath | lead |
| Low Clarinet | Clarinet, soft reed, dark Bore, Legato | lead |
| Pan Pipes | Pan pipe, Tongue 0.7, Air 0.4, reverb send | new: `breaths` |
| Shakuhachi Air | Flute, Lip 0.8, Air 0.6, slow Blow-in, Wheel → Overblow | new: `breaths` |
| Breath Pad | Flute, Poly, slow Blow-in and Blow-off, Air 0.5, chorus send | chords |

**New phrase `breaths`:** a slow mono melody at 80 BPM, 8 notes over two bars, mostly slurred (overlapping notes) with two re-tongued notes and one long held note of 2 s, so the attacks, the slurs and the breath noise show in the spectrogram.

## Tests that prove it works
- **Pitch:** Flute at note 72 and Clarinet at note 50, at the default breath, measure the note's frequency ±5 cents. Pan pipe at note 67 too.
- **Odd harmonics:** Clarinet at note 50: harmonic 2 is at least 15 dB below harmonics 1 and 3. Pan pipe at note 60: the same. Flute at note 72: harmonic 2 is within 20 dB of harmonic 1.
- **Threshold:** Breath 0.05, Air 0: after 1 s the harmonic level is at least 40 dB below that at Breath 0.6 (the note doesn't speak).
- **Overblow:** Flute with Overblow 1: the strongest peak is at 2 × f0 ±15 cents. Clarinet with Overblow 1: at 3 × f0 ±15 cents.
- **Blow-in:** with Blow-in 0.1 s, the tone reaches −3 dB of its steady level between 50 ms and 400 ms after the start.
- **Blow-off:** after key-up, the output falls to −60 dB within Blow-off + 100 ms.
- **Air:** Air 1 raises the noise floor between harmonics 2 and 3 by at least 20 dB over Air 0.
- **Legato:** in Legato, a move from note 72 to 74 settles at 74's frequency ±5 cents within 50 ms, with no step above the standard click threshold.
- **Stability and DC:** every model at Breath 1, Overblow 1, Air 1, Lip 0 and 1, notes 36 to 96, 10 s each: finite, below 0 dBFS, and the DC level below −40 dB.
- **Determinism:** two renders with the same seed are identical.

## Open questions
- **Breath controllers:** the matrix has no CC 2 source. Is Pressure enough, or should a "Breath" source be added to the matrix (appended to `Source::ALL`)?
- **Vibrato that fades in** (a player's delayed vibrato) needs a "via" route (Env scaling an LFO's depth), which the matrix doesn't have (D26). Leave it to the player's wheel for now?
- Add a sax-like conical bore (a third bore shape) later? It would need one more model and a different reed tuning.
