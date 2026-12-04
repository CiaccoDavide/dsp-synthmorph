# Instrument: Scan

## Identity
- **Engine id** (lowercase, stable, never renamed): `wavetable`
- **Display name** (short, for chips): `Scan`
- **One-line blurb** (shown as a tooltip): "A wavetable synth: scan through built-in tables of waves, then a resonant filter"

## The sound
The 1980s wavetable synths, in the spirit of the PPG Wave and the Waldorf Microwave: a single-cycle wave that changes shape as a Position control sweeps through a table of 32 related waves.
- **Character:** glassy, digital and animated. A slow sweep through a table gives evolving pads; a fast envelope sweep gives plucky, "talking" basses. The Step mode keeps the PPG's stepped, zippery scan; Smooth gives the Waldorf-style blend.
- **What it's for:** pads, digital bells, sync-like leads, vocal sweeps and basses.
- **Must never sound like:** aliasing on high notes, a click every time the scan crosses a wave, or a level that jumps when the scan moves.

## How it works
- **Six banks, built in `reset` from procedural spectra.** No sample files. Each bank is 32 frames; each frame is defined by its harmonic amplitudes and phases:
  1. **Classic:** sine → triangle → square → saw, morphing the harmonic amplitudes.
  2. **Pulse:** a pulse whose width narrows from 50 % to 3 %.
  3. **Sync:** a hard-synced saw whose slave ratio rises from 1 to 8 (computed in the time domain, then transformed and band-limited).
  4. **Formant:** a saw spectrum under two vowel formants that move through A, E, I, O, U.
  5. **Harmonic:** a single bright harmonic climbing from the 1st to the 32nd over a soft fundamental, an "organ scan".
  6. **Fold:** a sine through a wavefolder whose gain rises from 1 to 8.
- **Mipmaps:** every frame is stored at 10 band-limited levels, one per octave. Level k keeps harmonics up to 512 >> k, in a table of max(4 × harmonics, 256) samples, about 5400 floats per frame. Each level is made by an inverse FFT of the frame's spectrum.
- **Shared, read-only tables.** Six banks × 32 frames come to about 4 MB, and tables don't depend on the sample rate. The first `reset` in the process builds them; every engine instance (one per part) then holds a shared, read-only pointer. Building once avoids 8 copies.
- **Playback:** per render call, the voice picks the mip level whose top harmonic stays below 0.45 × sample rate at the highest pitch it will reach in this call. 4-point Hermite interpolation reads it.
- **Position:** 0 to 1 across the 32 frames.
  - **Smooth:** crossfades the two neighbouring frames.
  - **Step:** plays the nearest frame only. A frame change waits for the phase to wrap, so it's stepped but never clicks.
- **Two oscillators,** both reading the same bank:
  - Osc 2 is detuned by Detune and reads the table at Position + Offset;
  - Mix balances them;
  - a sine Sub sits an octave below.
- **Filter:** a 24 dB/oct `dsp::Ladder` low-pass with Cutoff, Reso, Keytrack and Vel → cutoff. Then `dsp::soft_limit`.
- **Scan and filter movement come from the part.** Presets route Env 1 → Position and Env 2 → Cutoff through the matrix, and an LFO → Position for slow sweeps. The engine has no envelope of its own, so the matrix is the single place to shape motion.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | bank | Bank | Classic, Pulse, Sync, Formant, Harmonic, Fold | Classic | | choice | which table of 32 waves to scan |
| 2 | position | Position | 0–1 | 0 | % | linear | where in the table: the wave's shape |
| 3 | frames | Scan | Smooth, Step | Smooth | | choice | blend between waves, or jump from wave to wave |
| 4 | mix | Osc 2 | 0–1 | 0 | % | linear | balance from osc 1 alone to osc 2 alone |
| 5 | detune | Detune | 0–50 | 7 | ct | linear | osc 2 tuning above osc 1 |
| 6 | offset | Offset | −0.5–0.5 | 0 | | linear | osc 2 reads the table this far from Position |
| 7 | sub | Sub | 0–1 | 0 | % | linear | a sine an octave below |
| 8 | cutoff | Cutoff | 20–20000 | 12000 | Hz | log | filter cutoff |
| 9 | reso | Reso | 0–1 | 0.1 | % | linear | filter resonance |
| 10 | keytrack | Keytrack | 0–1 | 0.5 | % | linear | the cutoff follows the keyboard (1 = an octave per octave, from C4) |
| 11 | velcut | Vel → cutoff | 0–1 | 0.3 | % | linear | harder notes open the filter, up to 3 octaves |

## Per-voice behaviour
- **Note start:** both phases reset to 0, so the attack is repeatable. The Step frame is chosen at start. The filter state is cleared.
- **Note release:** nothing in the engine. The part's amp release and the mod envelopes' release (which move Position and Cutoff) shape the tail.
- **Velocity:** loudness through the part. Timbre through Vel → cutoff, plus whatever the preset routes from Velocity in the matrix (Velocity → Position is a common one).
- **Pitch:** follows the keyboard, with bend. The mip level is chosen per render call from the highest pitch in the call.

## Polyphony and CPU
- **Typical use:** 8 to 16 voices.
- **Budget:** 2 oscillators, each with 2 frames × 4 interpolation reads in Smooth mode, a sine and a ladder per voice. Close to Analog's cost; 16 voices under 5 % of one M2 core at 48 kHz.
- **Memory:** about 4 MB of tables per process, built once. The table build in the first `reset` must take under 50 ms in release mode.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Scan Pad | Classic, Smooth, Env 1 (attack 2 s) → Position, Osc 2 at Offset 0.2, slow release | chords |
| Talking Bass | Formant, Env 1 (decay 0.3 s) → Position, Mono, low Cutoff with Env 2 → Cutoff | bass |
| Digital Bells | Harmonic, Step, Velocity → Position, short decay | arp |
| Sync Lead | Sync, LFO 1 (0.3 Hz) → Position, Osc 2 detuned, Mono with glide | lead |
| Fold Sweep | Fold, Smooth, LFO 1 (Global, 0.1 Hz) → Position, slow attack | drone |

`drone` is a planned phrase (Swarm, Hollow and Orbit). The first engine to need it adds it.

## Tests that prove it works
- **Pitch:** Classic, Position 0 (a sine): note 69 measures 440 Hz ±1 cent.
- **Frames:**
  - Classic at Position 0 has every harmonic above the 1st below −60 dB.
  - Classic at Position 1 is a saw: harmonics 1 to 20 sit at 1/n ±0.5 dB.
  - Pulse at Position 0 (50 %) has even harmonics below −40 dB.
- **Banks differ:** at Position 0.5, the six banks give pairwise different spectra (correlation below 0.95).
- **Aliasing:** Classic at Position 1 (saw), notes 96 and 108 at 48 kHz: every component below f0 is at least 60 dB down. The same with a +2 semitone bend held.
- **Mip switches:** a slow glide from note 36 to 108 shows no step above the click threshold, and the fundamental's level stays within ±0.2 dB.
- **Low notes keep their top:** note 36 (65 Hz) keeps the saw's harmonics up to 7 kHz within 1 dB of 1/n.
- **Smooth scan:** on a Position ramp from 0 to 1 over 4 s, the spectral centroid never jumps between consecutive 10 ms frames by more than 5 % of its total travel.
- **Step scan:** the same ramp in Step mode gives at most 32 distinct spectra, and the max sample step stays under the click threshold: frames change only at a phase wrap.
- **Detune:** Osc 2 at 0.5 Mix and Detune 10 ct beats at 440 × (2^(10/1200) − 1) ≈ 2.55 Hz ±10 % on note 69.
- **Filter:** Cutoff 1 kHz puts the 8th harmonic of note 57 (1760 Hz) at least 15 dB below Cutoff 20 kHz.
- **Shared tables:** two engine instances share one table set (pointer equality), and the second `reset` doesn't rebuild them.
- **Stability:** every macro at 0 and 1, Reso 1 and Cutoff 20 Hz: finite and below 0 dBFS.

## Open questions
- **Shared tables:** is a process-wide table set, built once in the first `reset` and then only read, acceptable? It needs a `OnceLock` (lock-free once built). The other choice is a smaller per-instance set (16 frames of 1024 samples, about 1 MB × 8 parts).
- **The table build** needs an inverse FFT in synth-core, which has no dependencies today. Promote `realfft` (already a dev-dependency) to a dependency used only in `reset`, or write a small radix-2 transform in `dsp/`?
- Should Osc 2 be able to read a different bank? That's one more choice macro.
- Very low notes (below about 40 Hz) lose harmonics above 512 × f0. Is that acceptable, or should the top level hold 1024 harmonics (twice the memory)?
