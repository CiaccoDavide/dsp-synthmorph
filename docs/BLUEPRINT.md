# Synthmorph blueprint

This is the architecture as built, plus the shape it is meant to grow into. If code and this file disagree, fix one of them in the same change.

## Product

- **What it is:** one instrument plugin (CLAP and VST3, plus a standalone app) that holds **8 parts**. Each part listens to a MIDI channel (or all of them) and plays its own **engine** (instrument). The parts are mixed to one stereo output.
- **Uses:** layering, keyboard splits and multitimbral sequencing all come from this design. Each part has a key range, a velocity range and a transpose, and the Parts card is a small mixer (mute, solo, level).
- **The UI's centre** is the spectrogram of the output, in Spectromorph's darkroom look.

## Crates

```
synth-core   DSP only. Synth (the rack) -> Part x 8 -> Allocator + Envelopes + EngineBank -> Instrument engines
plugin       specs (param table) · engine (audio wrapper) · presets · demo phrases · ui/ · nih-plug glue
live         cpal output, midir input, computer keyboard, demo mode + screenshots
demos        offline renderer: preset x phrase -> mp3 + spectrogram png, gallery page
xtask        nih_plug_xtask (bundling)
```

`nih-plug` is pinned to rev `de421011f41a6d10fc8c7a6084e4f4dee0143683`, the same as Spectromorph, and `Cargo.lock` started from Spectromorph's.

## Signal and data flow

```
host MIDI / CLAP events ─┐
midir (live) ─────────────┼─> Vec<Event> (sample-accurate, preallocated)
on-screen keys / panic ──> rtrb ring<Msg> ─┘
                                            │
params (FloatParam / atomics) ─> specs::settings() ─> Settings (plain struct, no heap)
host transport tempo (else the Tempo param) ─> Settings.tempo
                                            │
                     Engine::process(events, l, r, &Settings)
                                            │
                     Synth::process: split the block at event times
                       └─ Part::handle(msg)  · Part::render (adds into l, r)
                            ├─ Allocator + KeyStack: which slot plays which note (steal, sustain, mono/legato)
                            ├─ per-channel controllers -> per-voice smoothers; Glide per slot
                            ├─ per CONTROL (32) sample piece and slot: sources (velocity, key, controllers,
                            │    LFOs, mod envs, random) -> 8-route matrix -> Mods (macros, level, pan, pitch, env times)
                            ├─ EngineBank.get(kind).render(voice, ctx with modulated macros and pitch)
                            ├─ Envelope (amp ADSR with modulated times, kill fade) x curved velocity
                            │    x per-voice level/pan gain (ramped across the piece)
                            └─ level / pan smoothers, equal-power pan
                                            │
                     sends (3 per part, after level/pan/mute, ramped) -> FxRack buses
                     FxRack: the effects in chain order (fx_order); each hears its sends + the
                       outputs of the effects before it; outputs x Level add to the mix (D31)
                                            │
                     master gain
                                            │
                     Analyzer: FFT 2048 every 10 ms -> Column (160 log rows, + loudest part per row
                               from 8 per-part FFTs while part colours are on) -> rtrb -> UI
                     Meters: active voices, peak and keys down per part (atomics) -> UI;
                             the part-colours switch (atomic) <- UI
```

## synth-core

- **`event.rs`:**
  - `Msg` is one of `NoteOn { .., id }`, `NoteOff`, `Sustain`, `PitchBend`, `Control`, `NoteExpr`, `AllNotesOff` or `SoftPedal` (CC 67, D59). Channels run 0..=15.
  - `NoteOn::id` is the host's note id (CLAP `note_id` / nih-plug `voice_id`), `None` for MIDI. `Msg::note_on(ch, note, vel)` builds one without an id.
  - `Control { ctl }` is a channel-wide controller, 0..1: `ModWheel` (CC 1), `Pressure` (channel aftertouch), `Brightness` (CC 74).
  - `NoteExpr { expr }` is per note: `Tuning` (semitones), `Pressure`, `Brightness`. It finds its voice by `id` first, then by channel and key, and only reaches held notes.
  - `Event { time, msg }` carries a sample offset in the block.
- **`voice.rs`:**
  - `Allocator` holds `SLOTS = MAX_VOICES (32) + STEAL_RESERVE (8)` slots per part.
  - **Stealing order:**
    1. the same key on the same channel (a retrigger);
    2. otherwise, the oldest released note;
    3. otherwise, the oldest held note.
    The stolen slot gets a 3 ms kill fade while the new note starts in a reserve slot, so stealing never clicks.
  - The sustain pedal holds released notes.
  - `find(channel, note)` gives the held voice for a key (per-note expressions). `retarget` moves a sounding slot to another key (legato).
  - `KeyStack` (fixed, 128 keys) remembers the keys down, oldest first, for mono's last-note priority.
- **`glide.rs`:** `Glide` slides a voice's pitch in a fixed time along a straight line in note units.
- **`envelope.rs`:** a linear-attack ADSR whose decay and release are exponential, reaching −60 dB in the set time. A `Kill` stage fades out in 3 ms. `advance(&Adsr, n)` steps n samples at once (the mod envelopes, at control rate).
- **`dsp/`:** building blocks for engines, no heap.
  - `blep.rs`: polyBLEP / polyBLAMP and band-limited `saw`, `pulse` (width, DC removed) and `triangle`.
  - `svf.rs`: the TPT state-variable filter (`tick` gives LP, unity-peak BP and HP); `damping(reso)` runs 1/Q from √2 (Butterworth) to 0.02.
  - `ladder.rs`: the linear 4-pole TPT ladder solved without a unit delay; feedback up to `MAX_FEEDBACK` (3.9); `POLE_SPREAD` puts the −3 dB point at the cutoff with no resonance.
  - `prewarp`, `flush` (states below 1e-20 become 0, so tails never go denormal) and `soft_limit`.
  - `wavetable.rs` (D56; Scan, then Compass): `Wavetable::build(frames, spectrum)` turns each frame's spectrum into `LEVELS` (11) band-limited cycles by inverse FFT (`realfft`, D37): level k keeps `TOP >> k` harmonics (1024 down to 1) in `max(4 × harmonics, 256)` samples, with guard samples for Hermite reads, every level scaled by the frame's full-band peak. `read(frame, level, phase)` is allocation-free; `level_mix(hz, limit)` gives two levels and a crossfade so the top harmonics fade out over an octave; `analyse` turns a drawn cycle into a spectrum. The build allocates and runs only off the audio thread.
- **`modulation.rs`:** the mod sources and matrix (D26).
  - `ENVS` = 2, `LFOS` = 2, `ROUTES` = 8; `PITCH_RANGE` = 12 st; `TIME_OCTAVES` = 4.
  - `LfoShape` (Sine, Triangle, Saw, Square, S&H), `LfoMode` (Voice, Global), `Sync` (Off, 4 bars … 1/8D; `beats()`), `Lfo { shape, rate, sync, mode }` with `hz(tempo)`, and `LfoState` (phase and held value).
  - `Source` (Off, Velocity, Key, Wheel, Pressure, Brightness, LFO 1, LFO 2, Env 1, Env 2, Random) and `Dest` (Off, Macro(n), Level, Pan, Pitch, Attack, Decay, Release), each with an append-only index.
  - `apply(matrix, sources) -> Mods`; `Mods` turns sums into units (`macros(base)` clamped, `gain()`, `semitones()`, `time()`).
  - `Rng` is a xorshift for Random and S&H: no allocation, no syscalls.
- **`fx/`:** the master effects (D31). `FX` = 3 units with append-only ids: `CHORUS` 0, `DELAY` 1, `REVERB` 2.
  - `FxParams { chorus, delay, reverb, order }`: `on`, `gain` (0 when off) and `tail` per unit; `tail_seconds` adds up the audible tails.
  - `FxRack` owns a stereo bus per unit, the carry between them, the effects and a gain `Smoother` per unit. The synth `clear`s it, writes the sends into `bus(unit)`, then `process` runs the cascade and adds into the mix. A silent effect (gain 0, or quiet for longer than its tail) is skipped and cleared once, so it outputs exact zeros.
  - `order.rs`: `FxOrder`, an index into the 6 permutations (`NAMES`, `units`, `moved`).
  - `chorus.rs` (7 ms + Depth × 8 ms sine sweep, right side a quarter cycle behind), `delay.rs` (up to 4 s, synced or free, feedback ≤ 95 %, damping, ping-pong, a 50 ms glide on time changes), `reverb.rs` (FDN: pre-delay, 4 allpasses, 8 lines, Hadamard mix, per-line gains from Decay, damping).
  - `Line`: the shared power-of-two delay line (interpolated `read`, flushed `write`).
- **`smoother.rs`:** a linear ramp. Level, pan and master glide over 10 ms. Every new continuous param that the audio reads per sample must be smoothed.
- **`engine.rs`:** the engine API.
  ```rust
  pub trait Instrument: Send {
      fn info(&self) -> &'static EngineInfo;               // id, name, blurb, macros
      fn reset(&mut self, sample_rate: f32, max_block: usize); // may allocate: size per-voice state with SLOTS
      fn start(&mut self, voice: usize, ctx: &VoiceCtx);   // audio thread
      fn release(&mut self, _voice: usize) {}              // audio thread
      fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]); // write, not add
  }
  ```
  - `VoiceCtx` gives the note (fractional: glide, bend, note tuning, scale, A4 and Pitch modulation applied, so `note_hz(note)` is the frequency), the velocity (after the curve) and `played_velocity` (before it, for thresholds such as Squelch's accent), `key` (the key as played plus transpose, before glide, bend and tuning: Kit picks its drum from it, and `note - key` is the bend), `clock` (the part's sample count at the start of the call, or at the note in `start`, counted through silences, for state timed across notes), `mod_wheel`, `pressure` and `brightness` (0..1, smoothed), the part's 16 normalized macros **after modulation** (`[f32; MACROS]` by value, clamped 0..1), the sample rate, and the part's pedals: `sustain` (CC 64, D39) and `soft` (CC 67, D59). It has no lifetime.
  - **`Instrument::finished(voice)`** (D34, built with Kit) lets an engine end a voice whose output is already silent: `Part::render_chunk` frees the slot when the amp envelope is idle **or** the engine says so, key held or not (the allocator forgets the slot, so a later note-off does nothing).
  - **`Instrument::scope(voice, out) -> usize`** (D54) copies up to `SCOPE` (64) numbers of a voice's live state for the Engine card's backdrop; the default is 0 (none). `Part::scope` asks the newest sounding voice, `Synth::scope(part, out)` the part. Prism: 32 partial-pair levels; Glyph: the 16 row levels; Chorale: five (Hz, level) formants; Hollow: Material, then each mode's amplitude; Swarm: (cents, pan, level) per bird; Orbit: 32 normalized trail points over four note cycles (x and z for Lorenz).
  - **Decided but not yet built:** `begin_chunk(len, busy)` gives cross-voice engines a per-chunk snapshot point (D35); it lands with the first engine that needs it. `VoiceCtx::sustain` (D39) and `soft` (D59) landed with Hammer. The part's Flat velocity curve (D38) landed with Drawbar, and `played_velocity` and `clock` with Squelch (D46).
  - **The part owns the amp envelope, velocity, level, pan, bend, glide, play mode and tuning.** An engine only makes the raw voice signal.
  - The part calls `render` in pieces of at most `part::CONTROL` (32) samples, so pitch and controllers move at control rate. An engine reading a timbre control per call should ramp it across the call (the Sine does) so it never steps.
  - Each engine declares up to 16 `MacroSpec`s: id, name, (min, max, default), unit, scale (Linear, Log, Int or Choice) and a `blurb` (`.with_blurb`, the knob's tooltip). `map` and `unmap` convert between normalized and real values.
- **`engines/`:**
  - `EngineKind` is an append-only enum. `EngineBank` holds **one preallocated instance of every engine per part**, so switching engine is an index change that never allocates.
  - Each voice remembers the engine it started on, so switching engine never cuts a ringing note.
  - `sine.rs` is the placeholder engine. Its Tone is its macro; controllers reach it only through matrix routes (D13, D26).
  - `analog.rs` is the **reference engine** (D29): the model for new instruments. Per voice: two polyBLEP oscillators (saw, pulse with width, triangle), a square sub an octave below osc 1, xorshift white noise, then the SVF (LP 12, BP, HP) or the ladder (LP 24), with the cutoff in log2 Hz = Cutoff + Env amt × filter envelope + Keytrack × (note − 60) / 12. Its filter envelope is a `crate::envelope::Envelope` started in `start` and released in `release`. The continuous macros ramp across each render call (`Ramp`). The output passes through `dsp::soft_limit` (transparent up to ±2).
  - `fm.rs` is **Opal**, four-operator phase modulation. The eight algorithms are a `const` table of modulator bits per operator (every edge runs from a higher operator to a lower one, so operators render 4, 3, 2, 1). Op 4 feeds back on itself through the average of its last two outputs. The modulators share one `Envelope` (attack 0, M.Decay also as the release); the carriers other than op 1 fade by C.Decay (its top holds). An operator above Nyquist is silent. The output passes a two-pole 10 Hz DC blocker: a 1:1 pair puts a sideband at 0 Hz, detuned it wobbles below hearing, and feedback pushes op 4 off centre.
  - `pluck.rs` is **Strand**, a plucked string on `dsp/string.rs`. `start` builds one period of pick burst (noise blended with a soft pulse, low-passed by Hardness and velocity, mean removed, rotated to start near zero) and loads it into a `Waveguide`. The loop is a delay line, a first-order all-pass for the fraction (exact at the fundamental), four dispersion all-passes (Stiffness) and a one-pole loss filter (Damping, an f² law), with the gain set so the fundamental falls 60 dB in Sustain (Mute after key-up). The pluck position is a comb on the string's output, delayed by position × the true period, so its notches land on the harmonics exactly. A second string (Detune, chosen at note start) and a fixed three-peak body (100, 220, 420 Hz) follow.
  - `dsp/string.rs`: `Tune` (one loop's settings for a frequency), `Waveguide` (the loop, sized in `new`; a length change during a bend re-seeds the fractional all-pass so the output has no step) and `Comb` (a pluck or pickup position). Later string engines reuse it.
  - `prism.rs` is **Prism**, additive, on `dsp/partials.rs`. Once per render call it works out each partial's frequency (`f0 k^(1+stretch)`, plus drift) and level (tilt × odd/even × formant × comb × brightness), and the bank ramps the levels across the call. Partials at or above 0.49 × the sample rate are silent and skipped, never folded. The output scale is `1 / max(1.45 L2, 0.75 L1)` of the levels that hold still (tilt, odd/even, formant, the partial count), so the moving comb and the brightness decay don't pump the level. The comb's notches are placed relative to 440 Hz.
  - `dsp/partials.rs`: `Bank`, 64 recursive sine oscillators (a rotation per sample, renormalised per call) with left and right levels ramped across each call; a partial under −96 dB for the whole call costs nothing. Glyph and Drawbar use it too; Spiral, Fern and Life are meant to reuse it.
  - `glyph.rs` is **Glyph**, on `dsp/partials.rs` (16 of its partials, one per pixel row, at `note + row × Row step`). The pictures are `const` text art in `glyph_data.rs` (a 5 × 7 font drawn at double size, 16 × 16 shapes, 16 words). Each call reads the column under the read position; each row's level eases toward its pixel through two one-poles (Smear), from silence at note start. Spell keeps one letter counter and a held-key count for the part, both updated in `start` and `release` (a slot restarted while still counted as held was stolen, and stops counting).
  - `organ.rs` is **Drawbar**, on `dsp/partials.rs` (nine wheels plus the percussion partial, started with `Bank::start_at` at phases set by Click: 0 is a clean onset from zero). Wheel k sounds at `note × RATIOS[k]`, off by a `const` cents table (under 2 cents), halved until under 6 kHz. Drawbar level `10^(-3(8-n)/20)`, 0 off; leakage adds −50 dB of every wheel. Percussion is single-triggered from a held-key count (`start` / `release`, with Glyph's per-voice held flag for steals), decays per call and the bank ramps it. Per sample after the bank: the click (4 ms of differentiated, low-passed noise under a sin² window), the scanner (a per-voice delay line in one `Vec` sized in `reset`, swept `D/2 (1 − cos)` at 6.9 Hz, linear interpolation; C settings mix it 50/50 with dry), the drive (`(1−d)x + d·asym((1+7d)x)`, the negative side saturating sooner) and a 3 Hz DC blocker.
  - `acid.rs` is **Squelch**: a free-running polyBLEP saw, or a square made from it (`tanh(4(saw + 0.18))`: uneven, sloped top), into `dsp/diode.rs`, then a DC blocker and `soft_limit` with `1 + 3 × Drive` gain in front (a voice stays under 2). Per sample the cutoff is `log2(Cutoff) + Keytrack × (note − 48)/12 + 5 Env mod × env + Accent × (2.5 accent env + 2 sweep)` octaves; env and accent env are decay-only one-poles (Decay, and a fixed 0.2 s), reset in `start`, so a legato note (no `start`) keeps them. An accented note (`played_velocity × 127 ≥ Accent at`) gets `10^(Accent × 6/20)` gain and charges the engine's sweep, kept as a level and the `ctx.clock` it was set at, so its 0.35 s fall runs through silences and doesn't depend on voice order.
  - `dsp/diode.rs`: `Diode`, a diode-style four-pole low-pass: TPT one-poles at 1.2, 1.2, 1.2 and 4 × the cutoff (about −7 dB at the cutoff and −18 dB an octave up), a 100 Hz one-pole high-pass in the feedback, the loop solved without a unit delay. Feedback at full resonance is 0.93 × a conservative fit (`3.7 + 0.3 × ratio`) of the self-oscillation point for the actual ratio of the fourth corner to the others.
  - `chorale.rs` is **Chorale**, a formant voice. Up to three singers per voice (the second and third ±8 cents, with their own phase, vibrato rate and onset, and wobble) share five parallel `Svf` band-passes. The source is a Rosenberg-style glottal flow derivative (open quotient `0.85 − 0.55 × tension`, closing share `0.45 − 0.3 × tension` of it; the closure step band-limited with polyBLEP) plus breath noise gated by the flow. Per call the target vowel (Vowel through `chorale_formants::morph`, or the Word's step: each vowel held for 60 % of Word time, then a smoothstep glide) gives each filter's prewarped gain, damping (bandwidth over centre, the bandwidth at least 0.6 × f0) and level, ramped across the call; F1 is kept at least 1.05 × f0, and the levels are scaled by `0.0113 / sqrt(Σ level² × bw / f²)` so vowels carry similar energy. Output through `soft_limit`. The tables (Peterson & Barney F1–F3, standard F4–F5, singing-voice levels and bandwidths) and the eight words are `const` in `chorale_formants.rs`.
  - `epiano.rs` is **Tine**, an electric piano. A raised-cosine hammer pulse (4 ms soft down to 0.2 ms, never longer than 0.45 periods; the per-mode input gain is the pulse's own spectrum at that mode) drives four complex one-pole resonators (phasors: retuning per call or switching to the damper keeps their amplitude). Tine modes are 1, a bell at 7× falling to 5× up the keyboard (an eighth of the fundamental's ring time) and weak 2× and 3× detuned by Beating; Reed modes are 1, 2.01, 3.03 and 4.1. The fundamental rings `14 s × 2^(-(note-36)/18)` × Decay; `release` drops every mode to the Damper's time constant. The pickup is `tanh(d·x + d·Pickup) - tanh(d·Pickup)` with `d` = model drive + 8 × Bark × velocity³ and a makeup gain that keeps the peak; its DC is predicted from the modes' combined size every 8 samples (`pickup_dc`) and subtracted, then a 20 Hz 12 dB high-pass, the Tone one-pole and `soft_limit`.
  - `drums.rs` is **Kit**, a drum machine. `start` picks the drum from `ctx.key` (`drum_for`: the GM map 35–59, repeated by octaves) and resets the voice; a closed hat sets `choked` on every sounding open hat (a 20 ms decay). Each drum is its own loop: the kick a sine at `tune × bend × (1 + 6 × punch × pitch env)` (a 15 ms drop) plus a 0.4 ms click, through `tanh(d·x)/tanh(d)`; snare, rim and toms two sines with drops plus band-passed noise; hats, cymbal and cowbell polyBLEP squares (six at the 808 ratios, or 540 and 800 Hz) through a band-pass and one or two 12 dB high-passes; the clap noise bursts at 0, 10 and 20 ms, the last starting a tail 12 dB down. Envelopes fall 60 dB in their decay macro. `release` is ignored; `finished` turns true once every envelope of the voice is under -100 dB. Tone and `Vel to tone × (velocity − 0.7)` shift every filter (and the kick's punch) in octaves.
  - `hollow.rs` is **Hollow**, modal objects; its mode tables are in `hollow_modes.rs` (24 modes each for wood, a free bar; glass, a plate; and metal, a Chladni plate, with ratios, decays and levels, morphed on a log scale). Each mode is a complex phasor resonator `z = z·p + input` (`p = r·e^{iw}`, so retuning never clicks), and `bank()` recomputes the bank every call from Material, Size, Inharmonic (`ratio^(1+0.25·inharm)`), Decay and, after release, Release damp. Position weights each mode's input by `|cos(π k p)|`. Strike resets the voice and fires a raised-cosine mallet whose width follows Hardness; Bow is a friction curve `dv·e^{−(dv/W)²}` against the summed mode velocity, with rosin noise and a coupling floor so it starts quickly; Blow is noise band-passed at the note plus a little high-passed air. The output is `soft_limit`ed; `finished` turns true once nothing excites the voice and its energy is under -100 dB.
  - `swarm.rs` is **Swarm**, flocking oscillators. Each voice holds 12 birds (pitch offset in cents and its velocity, pan and its velocity, a home pan, a wander force, a phase). Once per call (dt = its length) `fly` runs the boids rules in pitch: Gravity (`-40·g·centre` on every bird, moving the centre to the note), Cohesion (`40·c·(centre − offset)`), Separation (`200·s·(spacing − |d|)` from any bird closer than `25·s` cents), Alignment (toward the others' velocity, weighted `1/(1+(d/100)²)`), Wander (a random force smoothed over 0.3 s, `1500·Energy`), damping 10/s and the Speed max clamp. In pan each bird is pulled to its home (spread evenly) under the same wander and alignment. `start` seeds the noise from the slot and key and scatters offsets, pans and phases; after `release`, Dispersal weakens Gravity and Cohesion and pushes birds outward. Each bird is a polyBLEP saw or triangle, or a sine, its phase step and pan gains (`sqrt((1∓p)/2)`, equal at the centre) ramped across the call; the sum × 1/√birds goes through a one-pole Tone and `soft_limit`.
  - `orbit.rs` is **Orbit**, a chaotic attractor. Each voice integrates (x, y, z) with RK2 at the sample rate (at least 128 steps a cycle, up to 16 a sample; the attractor runs at most at sr/8), with `h = System::period × f0 × Speed / sr`. Chaos sets Rössler's c (2.5–9), Lorenz's ρ (25–45) or the double scroll's α (8–10, with a bounded five-segment diode). Order adds `k (R cos φ − x)` to dx, φ a phasor at f0 (not × Speed), R the attractor's half-width and `k = Order × strength × 2π / period`: it entrains the orbit to the note. The output (a normalized X, Y, Z, X+Y or X+Z) goes through a 10 Hz DC blocker, Drive (`tanh`, normalized), a 2 Hz blocker, a knee above 0.9 and Tone (two one-poles). A state that is not finite or leaves its box goes back to its start point and is counted (`escapes`, zero in every test). Starts are 8 points on each attractor found in `reset`, kicked by Kick × velocity.
  - `strings.rs` is **Velvet**, a string machine (D55). One master phase per voice at the 16′ rate; the 8′ registers read it doubled, so they never beat. Violin: a polyBLEP saw plus a 3 kHz high-pass lift; Viola: a polyBLEP pulse (Viola PW, 10–50 %) with a 1.2 kHz band-pass; Cello: a 16′ saw through a low-pass at 6 × its pitch (150 Hz–2 kHz). Body adds two band-passes (450 Hz, 2.5 kHz); Tone is a 4-pole Butterworth low-pass (Vel bright scales it by 2^(3 × depth × (velocity − 0.5))). The ensemble: a 15 ms line per voice (sized in `reset`), three taps 120° apart round a 6 ms centre, each swept by 0.6 Hz ±2.5 ms and 6.5 Hz ±0.3 ms (× Speed, × Ensemble); tap 1 left, tap 3 right, tap 2 both, Width narrowing them; Ensemble dips the dry signal by up to 40 %. The sweeps restart at the same phase on every note; the start phase is hashed from the note and clock. Output through `soft_limit`.
  - `wavetable.rs` is **Scan** (D56). Six banks of 32 frames, each frame a spectrum (Classic morphs sine, triangle, square and saw coefficients; Pulse narrows 50 % to 3 %; Sync and Fold are drawn in the time domain at 16 384 samples and analysed; Formant puts two vowel bumps on a saw; Harmonic walks one bright harmonic up 1 to 32), built once per process into `dsp::wavetable::Wavetable`s held in a `static OnceLock` (D36) and shared as `&'static` by every part. Two oscillators (Osc 2: Detune, Offset, Bank 2) and a sine Sub; Smooth crossfades neighbouring frames, Step picks the nearest and changes it only at a phase wrap. Each oscillator reads two mip levels per call (`level_mix`, at 0.45 × sr). Then the ladder (Cutoff, at C4, plus Keytrack and 3 octaves × Vel cutoff × velocity), and `1.15 × soft_limit`.
  - `pd.rs` is **Kink** (D57). Each line reads `cos(2π·φ′)`, with φ′ the phase bent by a piecewise-linear transfer (`pd::transfer`): Saw, Square, Pulse, Double and Saw-pulse narrow a knee from half a cycle at DCW 0 (a pure cosine) exponentially toward 0.004 cycles at DCW 1, never narrower than 2 samples at the current pitch. Reso 1–3 are a cosine at 16^DCW × f0 (capped at 0.45 × sr) under a saw, triangle or trapezoid window, the window's step at the cycle start smoothed by a polyBLEP. A line with an alternate wave plays it on odd cycles. Two lines (Interval 2, Detune), Lines and Ring mix them; one shared DCW `Envelope` scales both DCWs with Vel DCW and DCW key, ramped per call. Then a 10 Hz DC blocker and `soft_limit`.
  - `vector.rs` is **Compass** (D58). One `dsp::wavetable::Wavetable` of 11 frames (Sine … Bright) built once per process; Noise is xorshift white noise through a 4-pole low-pass at 8 × the source's pitch. `weights(x, y)` is bilinear on the diamond (North `u·v`, East `u(1−v)`, South `(1−u)(1−v)`, West `(1−u)v`, adding to 1, positions outside pulled to the edge). The position is X/Y + Size × `path(shape, travel(loop, trips))` (or `wander(seed, trips)`, four smoothed random steps a trip), where `trips` starts at Phase and grows by the call's length over Path time; it glides with a 3 ms one-pole per call, and the weights are ramped across the call. East and West play Interval; Detune is ±half its cents on each pair. Then an `Svf` low-pass (Cutoff, Reso, 3 octaves × Vel cutoff) and `1.2 ×` a limiter linear to ±1.
  - `piano.rs` is **Hammer** (D59). Per voice, 72 decaying complex rotators: 40 partials on string 1 and 12 on each extra string (1 string below key 32, 2 to 46, 3 above), at n·f1·√((1+Bn²)/(1+B)) with B, the aftersound's T60 and a tuner's stretch from small key tables (Grand, Upright ×1.6 stiffer and ×0.7 shorter), plus 8 sympathetic rotators where the strings an octave, a twelfth and two octaves below would answer. Each rotator's rotation and decay coefficient is cached; its decay eases from fast (the prompt sound, 85 % on multi-string notes, T60 × 0.2) to slow, and its level is pinned to that two-rate envelope at every call's end. The hammer weights partial n by `|sin(πn/8)| · n^-(2−2h) / (1 + (n/(1+40h²))⁴)` (h from Hardness, Vel bright and velocity), normalised to equal energy, each partial from its own phase, faded in over a 4 to 1 ms raised-cosine contact. `release` damps notes up to 88 to the Damper time constant. A 7 ms noise knock rings three `Svf` band-passes (Soundboard), the sympathetic rotators double with `ctx.sustain`, `ctx.soft` strikes one string fewer at half the hardness. A re-struck key copies the ringing voice's rotators, rescaled by the two velocities, and strikes in phase with them. Then an `Svf` low-pass (Tone), `soft_limit` at the post-velocity level, and a key pan (±0.3).
  - `clav.rs` is **Snap** (D60), on `dsp::string`. `start` loads one period of a half-sine pulse 0.3 to 1.5 ms wide (narrower with Hardness × velocity), through a one-pole low-pass that opens with it, mean removed, scaled so the Upper pickup peaks at 1, into a `Waveguide` with no stiffness and a bright loss (4 µdB/s/Hz², more with Mute). Two `Comb`s read it at 1/9 and 1/5 of the period (Upper, Lower; Both adds them at 0.85, Thin subtracts them). Mute pulls the T60 from Sustain toward 0.15 s (log). `release` eases the loop to the Damp T60 over 4 ms and, scaled by Thump, adds a 3 ms negative half-sine through a 500 Hz low-pass into the loop (`Waveguide::excite`) and a 15 ms noise burst through two 400 Hz one-poles to the output. Then an asymmetric tanh clip (Drive, unit slope, a 15 Hz DC blocker after it), the tone switches (`Svf`: Soft a 4-pole low-pass at 1.5 kHz ×2, Medium 3 kHz, Treble HP 200 + LP 6 kHz, Bright HP 400 + a +6 dB peak at 3 kHz ×0.7), the wah (an `Svf` band-pass, Q 4, at 350 × 7^Wah, blended by Wah amt at 1.5× gain, skipped at 0) and `soft_limit`.
  - `harpsi.rs` is **Quill** (D61), on `dsp::string`. Up to three `Waveguide`s a voice (8' I, 8' II at +Spread, 4' an octave up at −Spread/2; Registers picks them, the rest cost nothing), no stiffness, T60 = Sustain × 2^(−(note−60)/24) ÷ (1 + 7 Buff), extra loss from Bright decay² and Buff, easing to the Damper T60 over 3 ms at key-up. The pluck is the bridge force of a plucked triangle, one period of a two-level wave (`+1` for pluck point × period, zero mean), area-sampled at the true fractional period (pluck point 1/8 to 1/40 with Lute, 8' II at 0.85 of it), and fed into the loop one sample a tick (`Waveguide::excite`) through a one-pole low-pass at 400 × 2^(5.5 Quill) Hz (lowered by Touch × (1 − velocity)) and its 256-sample tail, so the loop holds exactly that shape and its notches stay deep. Each string waits its turn (Stagger) on a per-string countdown. A 3 ms high-passed noise burst at each pluck (Pluck noise); at key-up a 20 ms noise burst through two 600 Hz one-poles and a 5 % re-pluck of each string (Jack thump). Three `Svf` band-passes (200, 520, 1500 Hz) mixed by Soundboard, then `soft_limit`.
  - `vibes.rs` is **Vibe** (D62). Per voice, five complex one-pole rotators (the bar's modes, from a `const` table per Bar: ratio, T60 factor, level, and whether the centre is a node) and a sixth for the tube. Coefficients are recomputed per call and lerped per sample. `start` clears them and sets each mode's drive from Strike (antisymmetric modes × cos(π/2 · Strike)); the mallet is a unit-area raised cosine 4 to 0.3 ms wide (Mallet, plus Vel mallet × (velocity − 0.7)), never longer than 0.7 of the fundamental's period, fed into every mode, plus a 1 ms burst of 3 kHz high-passed noise (Click). Ring is the fundamental's T60 at C4, halved per two octaves up and scaled per mode. The tube is driven by the fundamental mode, its own T60 0.3 s, unity gain at its pitch, at up to 1.8× (Vibes only). The motor: phase and a ±5 % × Spread speed factor drawn from the engine's xorshift at note start; its speed glides (0.4 s) and its depth fades below 0.5 Hz; it scales the tube by 1 − Depth × open and the bar by 1 − Depth/3 × open. `release` eases every T60 to Damper over 3 ms (the tube to half of it). Output × 0.44 (Glock × 1.3), +1 dB per octave from C4, then `soft_limit`.
  - `wind.rs` is **Breath** (D63). Per voice, a bore delay line and a jet delay line (its own linear-interpolated `Line`), a breath envelope (linear Blow-in and Blow-off, a velocity overshoot over 30 ms), Air noise and a band-passed Tongue burst. The flute and the pan pipe close the bore through a one-pole reflection filter, a DC blocker inside the loop and the jet (`x − x³`, offset by Lip); the flute's bore is a period long and also radiates the jet's flow with a square term (its 2nd harmonic), the pan pipe's is half a period with an inversion (odd harmonics). The clarinet closes a half-period bore through a reed table and a register vent (two taps a third of the way down). Overblow shortens the jet to half a period of the next register, or opens the vent. The delays have the filter's phase delay and a measured jet lag taken off, so the default breath plays in tune.
  - `bowed.rs` is **Bow** (D64). Per voice, the string is two segments meeting at the bow: the bridge side a linear-interpolated delay (so the bow point can move), the neck side whole samples plus a first-order Thiran all-pass (bridged on a length change with `Allpass1::state`/`hold`, as `Waveguide` does). The bridge reflects through an f²-law loss filter (`Tune`); its delay comes out of the bridge side, so the bow sits at Position of the loop. The bow's friction curve `(|Δv·s| + 0.75)^−4` takes its slope from Pressure scaled by the force a player would need (the bow's speed, its position, the key). While bowed the loop gain is 0.97 at the fundamental; once the bow has lifted (its weight comes off over Lift while it keeps moving) it is the Ring T60. The bridge's force feeds four open-string combs per body (tuned in `reset`) and a body of four SVF band-passes.
  - `west.rs` is **Fold** (D65). Per voice, at 2× the sample rate: a modulator (sine, or polyBLEP triangle, saw and square) bends the carrier's phase through zero (FM 1 is two cycles), pulses its level (AM) and moves the fold; the carrier (a sine-to-triangle blend) goes through a sine wavefolder `sin(π/2 · g · u)` with first-order ADAA (gain 1 to 12 along Fold^1.5, faded in below Fold 0.1), then a 2-pole SVF low-pass whose cutoff moves every 8 samples, and down through `dsp::halfband` (two chains of three all-passes). One vactrol state per voice drives the gate: it charges in 1.5 ms, pings for 5 ms (or holds the strike while the key is down) and discharges with a time constant of 0.65 × Decay that grows to 3× as it empties. Both mode opens the cutoff (20 Hz × 2^(10 v^1.3), tracking the key by the square root of its pitch) and the level (v^1.5) together; Filter keeps the level except over the last 1 %; Gate keeps the cutoff open. A restart on a sounding voice resets both phases and glides from the old output over 2 ms. A pinged voice ends once its gate is closed and it is silent (`finished`).
  - `dsp/halfband.rs`: `Halfband`, a 2× decimator: the elliptic polyphase IIR halfband (two chains of three first-order all-passes, averaged; transition 0.05 of the input rate), its coefficients worked out in `new` without allocating. Flat within 0.1 dB to 0.4 of the output's Nyquist and more than 60 dB down on everything that would fold back from above 0.55 of it.
  - Engines: `EngineKind::ALL` = Sine, Analog, Fm (Opal), Pluck (Strand), Prism, Glyph, Organ (Drawbar), Acid (Squelch), Chorale, Epiano (Tine), Drums (Kit), Hollow, Swarm, Orbit, Strings (Velvet), Wavetable (Scan), Pd (Kink), Vector (Compass), Piano (Hammer), Clav (Snap), Harpsi (Quill), Vibes (Vibe), Wind (Breath), Bowed (Bow), West (Fold).
- **`part.rs`:**
  - `PartParams` holds on, channel (0 = omni), engine, voices, level, pan, amp ADSR, bend range, macros, `mode` (Poly / Mono / Legato), `glide` (s, 0 = off), `glide_mode` (Always / Legato), `vel_curve` (Soft / Linear / Hard / Flat), `mpe` and `mpe_bend`, plus `mod_env: [Adsr; 2]`, `lfo: [Lfo; 2]` and `matrix: [Route; 8]`.
  - **Modulation per voice:** at note-on the part restarts the voice's mod envelopes and Voice-mode LFOs and draws its Random value. In `render`, the Global LFOs advance first (their value per piece is kept in `glfo_at`); then, for each voice and each `CONTROL` piece, `mods()` evaluates the matrix, `ctx()` builds the modulated `VoiceCtx`, the engine renders, and the amp envelope (times scaled) × velocity × the ramped level/pan gain is applied. The mod envelopes and voice LFOs then advance by the piece. Release gates the mod envelopes with the amp one. All state is sized in `reset` (`glfo_at` from `max_block / CONTROL`).
  - `Part` ties together the allocator, key stack, envelopes, glides, bank and smoothers.
  - **Controllers are tracked per MIDI channel** (bend, wheel, pressure, brightness) and each voice follows its own channel. With `mpe` on, the part listens to every channel, channel 1 is the zone master (reaches every note, bend on `bend_range`) and members add their own (bend on `mpe_bend`). Pressure and brightness take the larger of channel and note values.
  - Each voice smooths its pitch offset (bend + note tuning), wheel, pressure and brightness over 10 ms.
  - `Part::handle` drops messages carrying a non-finite value (NaN or infinite velocity, bend, controller or expression): a NaN would stick in engine state.
  - **Mono:** one voice, last-note priority. A new note retriggers (the old voice takes the 3 ms kill fade, as in stealing). Releasing it while older keys are down moves the voice back to the newest one without a new attack.
  - **Legato:** like Mono, but a new note while the voice is on (key or pedal) moves the voice without retriggering.
  - **Glide** starts from the sounding mono voice or the last note played (Poly glides too, D11). `Legato` glide mode glides only while another key is down.
  - **Ranges:** a note-on plays on a part only when `listens(channel)` and `in_range(key, velocity)`: `key_lo..=key_hi` on the key pressed (before transpose, D18) and `vel_lo..=vel_hi` in MIDI units (1..127). An inverted range holds nothing. Note-offs, pedal and controllers are not range-filtered, so a held note always releases.
  - **Transpose** (±24 st) is added to the key at note-on, before the scale table and glide.
  - **Mute and solo:** `Part::render` takes `audible`. When false the level smoother fades the output to 0 over 10 ms but the voices keep playing (D17).
  - `Part::render` also writes what it added, mono, into an optional buffer (the part colours, D21). `keys_down` gives the keys held as a 128-bit mask (D23).
- **`synth.rs`:**
  - `Settings` holds master, `tempo` (BPM for synced LFOs, D27), `tuning` (`Tuning { a4, scale: [f32; 128] }`, the scale table being the hook for later tunings) `fx: FxParams` and `[PartParams; 8]` (each with `sends: [f32; FX]`).
  - `Synth` renders in chunks of at most its scratch size: each part renders into a stereo scratch, is added to the mix and feeds its three ramped sends into the `FxRack`; the effects run, then the master gain.
  - `Synth::process` overwrites the outputs. It splits the block at every event time, so a note-on at offset 100 starts at sample 100.
  - After `process`, `part_output(part)` is that part's mono output for the block (before master, up to `max_block` samples) and `keys_down(part)` its keys held.
  - **Solo is exclusive-additive:** while any part has `solo`, only soloed parts are audible. `PartParams::audible(any_solo)` is `!mute && (!any_solo || solo)`, so mute wins over solo.

## plugin

- **`specs.rs`: the parameter table.**
  - **Order:** the global block first (`master`, `tune`, `tempo`; `GLOBAL_COUNT` = 21), then for each part `PP_COUNT` (67) fixed params followed by 16 macros. `COUNT = 21 + 8 × 83 = 685`.
  - **Ids:** `master`, `tune`, `tempo`, then the effects (`chorus_{on,rate,depth,level}`, `delay_{on,time,sync,feedback,damp,pingpong,level}`, `reverb_{on,size,decay,damp,predelay,level}`, `fx_order`; host group "FX"), `p{1..8}_{on,channel,engine,voices,level,pan,attack,decay,sustain,release,bend,mode,glide,glide_mode,vel_curve,mpe,mpe_bend,keylo,keyhi,vello,velhi,transpose,mute,solo}`, then the mod params `p{n}_env{1,2}_{attack,decay,sustain,release}`, `p{n}_lfo{1,2}_{shape,rate,sync,mode}` and `p{n}_mod{1..8}_{src,dest,amt}`, the sends `p{n}_send_{chorus,delay,reverb}` (`Pp::send(unit)`), and `p{1..8}_m{1..16}`.
  - The mod rows are generated in a loop; `Pp::env(k, stage)`, `Pp::lfo(k, field)` and `Pp::route(k, field)` find them, and `Pp::is_mod` marks them. Host groups: "Part N" and "Part N/Mod".
  - `Pp::ALL` lists the part params in order. `Pp::is_placement` marks on, channel, the ranges, mute and solo: where a part sits in the rack rather than how it sounds. `Pp::key` is the id without `p{n}_`.
  - Key ranges display as note names (`C4` = 60).
  - Glide's range starts at `GLIDE_OFF` (1 ms), which reads and plays as Off.
  - `format(spec, v)` is the display text; `parse(spec, text)` reads it back (units, note names, pan, Off) and the plugin uses both for every param, so host text round-trips (D33).
  - `index(P)` is an O(1) `const fn`. `specs::settings(|i| plain_value)` builds `Settings` the same way for the plugin, the live app and presets.
  - **Adding a fixed part param:**
    1. Raise `PP_COUNT`, which renumbers every later index. That is fine, because hosts store ids, not indices.
    2. Append the id to `ids.txt` for every part.
- **`engine.rs`:** `Engine` wraps `Synth` for both hosts. It gathers host events and UI notes, runs the analyzer (`Column`, `ROWS = 160`, 30 Hz–18 kHz) and updates the `Meters`.
  - `Meters` (atomics): voices, peak and keys down per part from the audio thread; `set_part_colours` and `set_scope_part` from the UI. After each block the engine stores the shown part's `Synth::scope` (`store_scope`; the UI reads it with `scope`). While part colours are on, the analyzer keeps a ring per part and fills `Column::part` with the loudest part per row (`NO_PART` below −90 dB).
  - `tests/no_alloc.rs` (debug) runs `Engine::process` with part colours on and off, oversized blocks included.
- **`presets.rs`:**
  - JSON holds `params` (non-macro values by id) and `macros` (per part, keyed by **engine-local macro ids**, in engine units). That way presets survive engines gaining macros.
  - Built-in factory presets live here. `is_sound(i)` leaves out the tempo: loading a preset keeps the BPM, and `same_sound` ignores it (D27). User presets go to `~/Library/Application Support/Synthmorph/Presets`.
  - Multi files carry `"kind": "multi"` (a file with no kind is a multi). **Part presets** (`PartPreset`, `"kind": "part"`) hold one part's sound: the non-placement params keyed by `Pp::key`, plus its macros by engine-local id. `apply_to(preset, part)` keeps the target's placement (D16). User part presets go to `Presets/Parts/`; the factory part presets are the parts of each factory multi (`factory_parts`).
  - Each loader rejects the other kind.
- **`demo.rs`:** the MIDI phrases (`chords`, `bass`, `lead`, `arp`, `split`, `dynamics`) used by demo mode and `render_demos`. `split` plays a bass line below C4 and chords from C4 up on one channel; `dynamics` plays each chord soft, then hard (velocity layers). `tempo(name)` is each phrase's BPM, which demos pass as the host tempo.
- **`ui/`:** these files are shared by the plugin editor and the live app, through the `ParamAccess` trait (norm, set, meters, send note).
  - `theme.rs` and `knob.rs` come from Spectromorph. `theme::PART_COLORS` gives one accent per part. Knob labels and values shrink to fit their cell (`fitted_label`, `fitted_value`, tested for every macro name and choice).
  - `skins.rs` (D53): one `Skin` per engine (fill, border, text colours, accent, `KnobStyle` with cap shape and per-knob cap colours, ornaments, and an optional `Live` backdrop), an exhaustive match. `layout::card_chrome_skinned` draws the Engine card in it; the other cards keep the shared look.
  - `live.rs` (D54): one painter per `Live` kind, drawn faintly below the engine picker from `Meters::scope`. Each checks the length it gets and draws nothing on a scope it doesn't know (a block after an engine change).
  - `layout.rs`:
    - **header:** wordmark, preset bar, Panic (which also lets go of the keys the UI holds);
    - **centre:** the Spectrogram card (palettes and the **Parts** chip for part colours) and the Parts card;
    - **bottom:** the selected part's Engine (titled "N · engine"; an engine dropdown (`engine_picker`: a pill opening a scrolling list of `EngineKind::ALL`, blurbs as tooltips; `Gui::open_engine_menu` opens it for demo shots) plus up to `MACROS_PER_ROW` = 6 macro knobs per row; `engine_info` lets `Gui::engine_override` show `WIDE_TEST_ENGINE` for layout checks), Voice (A D S R Voices / Mode Glide Glide-on Velocity Transpose), Part (Level Pan Channel / Bend MPE MPE-bend), Range (Key low, Key high / Vel low, Vel high) and Master (Master / Tune, `MASTER_W` wide so its title fits) cards. Cards are `CARD_ROWS` (2) knob rows tall, and every card title fits its card (tested);
    - **the Play / Mod / FX switch** (`view_switch`, a `STRIP_H` strip above the bottom cards, D28, D32; `Gui.page` is a `Page`). In Mod view the cards after Engine are `modview`'s; the FX view is all `fxview`'s;
    - the keyboard below the cards.
    - Every knob has a tooltip (`specs::tip`, `MacroSpec::blurb`).
    - **Sizes:** the plugin editor is `EDITOR_SIZE` (1200×760). `MIN_SIZE` (1170×700) is the smallest the UI fits with a 16-macro engine, in both views (D22, D28); the live app adds its footer. The bottom cards never flex; the spectrogram and Parts card do (`parts::MIN_H`).
  - `parts.rs`: the Parts card is a mixer. Each row has the power dot, engine, channel, **M**ute and **S**olo (Cmd/Ctrl-click: exclusive), a level fader with the peak meter inside (it mirrors the Level knob; double-click resets) and the voice count. Click a row to select the part.
    - Right-click a row for Copy part, Paste part, Load part preset and Save part as. The clipboard (`Gui::clipboard`) is a `PartPreset`, so paste and part presets share one path (`paste_part`) and keep the placement.
    - `RowLayout` places the row's controls; a test checks they never overlap.
  - `keyboard.rs`: on-screen keys (Shift-click latches), plus the computer keys A W S E D F T G Y H U J K, with Z/X to change octave and 1–8 to select a part. Keys held on any part (from `Meters`) light in that part's colour (D23).
  - `modview.rs`: the Mod cards. **Envelopes** and **LFOs** are knob rows tagged 1 and 2 (the LFOs title holds the Tempo drag, `GLOBALS`); **Matrix** has a row per slot with source and destination pickers and a bipolar amount bar. Destinations take the engine's macro names (`dest_label`).
  - `fxview.rs`: the FX cards (D32): Sends (the selected part's), the effects in chain order (each `FX_CARD_W` wide, with `<` `>` and On/Off chips; an effect that is off dims its accent), then Master. `homes` lists the params each card owns.
  - `preset_bar.rs`: previous/next, the preset menu (multi presets, then the selected part's Load into part, Save part and Init part, D24) and Save.
  - `view.rs`: the spectrogram with Magma, Aurora and Ember palettes. History keeps dB and the loudest part per pixel, so palette and part colours recolour the whole image at once.
- **`lib.rs` / `editor.rs`:** the nih-plug glue.
  - One `FloatParam` per spec row. MIDI is `MidiCCs`. Pitch bend, CC 1 (wheel), CC 74 (brightness), channel pressure, CC 64 (sustain), CC 67 (soft pedal) and CC 120/123 (all notes off) are mapped. Poly aftertouch and the CLAP/VST3 note expressions (tuning, pressure, brightness) become `NoteExpr`, keeping the host's `voice_id`. The live app's `midi::decode` maps the same MIDI.
  - UI state persists with the project: the preset name, the palette, the selected part, part colours and the Play / Mod / FX view (`mod_view`, `fx_view`).
  - `process` reads `context.transport().tempo` and passes `tempo(host, param)` into `Settings.tempo` (D27).
  - `process` returns `ProcessStatus::Tail(tail_samples(..))` while some part that is on sends to an effect (the summed tails of the audible effects, D31), else `Normal`.
  - The editor talks to the params as **plain values**, because the spec table's normalization is not nih-plug's for log ranges.

## Live app and demos

- **`synthmorph_live`:**
  - Has an output device picker, MIDI from every port (`--midi NAME` to filter) and the last session restored.
  - `--demo PHRASE` plays a phrase through an engine at real-time pace with no audio device. With `--screenshot PNG --after S [--card TITLE] [--part N] [--set ID=VALUE]... [--part-colours] [--menu] [--wide-engine] [--mod] [--fx]`, it saves the window (or one card) and exits. `--set` sets any parameter by id (plain value) after the preset loads.
- **`render_demos`:**
  - Its `SAMPLES` list covers every factory preset, and `check_coverage` asserts that.
  - `--gallery` renders every preset × every phrase and writes `docs/SAMPLES.md`.
  - `--manual-data PATH` writes every param (part params once), every engine's macros and every factory preset with its sample, as JSON for the manual.

## Docs, icon and release

- **Manual:** `docs/manual/manual.html` → `scripts/build-manual.sh` → `docs/Synthmorph-Manual.pdf` (headless Chrome, then Ghostscript). The build first runs `scripts/manual_modules.py`, which fills the `<!-- BEGIN:… -->` blocks (engine knob tables, preset pages, parameter list, version) from `render_demos --manual-data`, then `number_manual.py` (page numbers, contents, `data-ref`). Pictures come from `scripts/build-manual-media.sh` (demo mode) into `docs/manual/media`, plus the README samples.
- **Icon:** `scripts/icon_svg.py` draws `assets/icon/icon.svg`; `scripts/build-icon.sh` renders the PNGs (the live app embeds `icon-256.png`) and `Synthmorph.icns`.
- **Release:** the version is in the workspace `Cargo.toml` with `CHANGELOG.md`. `cargo xtask bundle-universal synthmorph --release`, then `scripts/install-macos.sh` and `scripts/validate.sh` (clap-validator; pluginval at strictness 8). Both pass at 1.0.0 (D33).
- **Performance:** `cargo test --release -p synth-core --test perf -- --ignored --nocapture` prints µs per 512-sample block for each engine at 1, 8 and 8 × 16 voices, and the effects' cost. The README and the manual carry the table.

## Invariants (tested)

| Invariant | Test |
|---|---|
| A note sounds at its pitch (±1 cent), starts on its exact sample, releases to silence | `synth-core/tests/voices.rs` |
| Splits and velocity layers send each note to exactly one part; ranges test the key pressed; transpose; solo is exclusive-additive, mute wins and fades without a click | `synth-core/tests/rack.rs` |
| Part presets round-trip and keep the target's placement; part and multi files don't mix; paste keeps placement; the split preset routes bass and chords | `plugin/src/presets.rs`, `plugin/src/ui/parts.rs` |
| Mono returns without an attack; legato keeps the level; glide is halfway at half time; wheel, pressure, poly aftertouch, note ids, per-channel and MPE bend, A4, scale and velocity curve are heard | `synth-core/tests/play.rs` |
| Polyphony cap holds; stealing never clicks; sustain holds; channels filter; panic silences | `voices.rs` |
| The audio thread never allocates, for every engine, play mode, glide, MPE, controller and expression, and extreme values | `synth-core/tests/no_alloc.rs` (debug) |
| Param table complete, ids unique and append-only, norm round-trips | `plugin/src/specs.rs` |
| Presets round-trip and tolerate unknown/missing keys | `plugin/src/presets.rs` |
| Every param has exactly one home on screen; cards fit 1200×760 and `MIN_SIZE`, with a 16-macro engine too; keyboard below cards; every knob has a tooltip; 1–8 select parts | `plugin/src/ui/layout.rs` |
| Each part's output holds only its notes and the parts add up to the mix; keys down follow each part and its range | `synth-core/tests/rack.rs` |
| Part colours name the loudest part per row; keys down reach the meters; the engine wrapper never allocates | `plugin/src/engine.rs`, `plugin/tests/no_alloc.rs` (debug) |
| Shift-click latches, Panic forgets; keys light in their part's colour; Init part keeps the placement; part colours tint pixels | `ui/keyboard.rs`, `ui/parts.rs`, `ui/view.rs` |
| A 5 Hz LFO on Pitch at ±1 st is a 5 Hz, 1 st vibrato; synced LFOs follow the tempo; velocity and a mod env on Tone are heard in the spectrum; a macro never leaves 0..1; key spreads pan; voice LFOs restart and global ones run free; level modulation never clicks; Random differs per note | `synth-core/tests/modulation.rs` |
| The audio thread never allocates with every part's full matrix, every LFO shape, sync and mode, and extreme tempi | `synth-core/tests/no_alloc.rs` (debug) |
| Wobble Bass's tone moves with its LFO and holds without its routes; the tempo is not part of a sound | `plugin/src/presets.rs` |
| Both views (Play, Mod) fit `EDITOR_SIZE` and `MIN_SIZE`; every mod param has one home | `plugin/src/ui/layout.rs` |
| Analog: every waveform at its pitch (±1 cent), osc 2 at its detune, sub, pulse width and noise heard; a 3951 Hz saw's aliases below f0 are 60 dB down; every filter is −3 dB ±1.5 at its cutoff, LP 12 ≤ −12 dB and LP 24 ≤ −24 dB two octaves up; maximum resonance stays finite for 10 s; every macro at either end stays finite; the filter envelope and key tracking are measured; a slammed Mix never clicks | `synth-core/tests/analog.rs` |
| Filter tails flush to exact zero (no denormals) | `synth-core/src/dsp/svf.rs`, `dsp/ladder.rs` |
| The delay echo lands at its time (±1 sample) and feedback and ping-pong repeat it; reverb RT60 within 20 % at three sizes, damping and pre-delay heard; a part that sends nothing is bit-identical to no effects; the chain order decides what feeds what; the chorus moves the pitch and sends never click; an effect switched off fades and goes to exact zero; every effect stays finite at its extremes | `synth-core/tests/fx.rs` |
| The audio thread never allocates with every send, order, on/off and extreme effect setting | `synth-core/tests/no_alloc.rs` (debug) |
| The plugin's tail covers the longest effect, and is 0 when nothing sends | `plugin/src/lib.rs` |
| The FX view shows the sends and the effects in chain order and fits; every FX param has one home | `plugin/src/ui/layout.rs` |
| Every factory preset stays below 0 dBFS on every demo phrase | `plugin/src/presets.rs` |
| Every factory preset has a demo sample | `demos` (`check_coverage`) |
| Bass + Pad splits the bass and layers two sounds above it; Velocity Keys sends soft and hard notes to different parts | `plugin/src/presets.rs` |
| Every param's display text parses back to the same text; typed units, note names and pan read right | `plugin/src/specs.rs` |
| The README's Controls name every param label and every engine knob | `plugin/tests/readme.rs` |
| The manual has a description for every factory preset and no stale ones | `scripts/manual_modules.py` (build fails) |

## Where it grows (see docs/plans)

1. ~~**The voice layer:** mono, legato and glide; mod wheel and aftertouch; MPE and CLAP note expressions; tuning.~~ Done (phase 1).
2. ~~**The rack:** key and velocity ranges (splits and layers), mute and solo, part copy and paste, part presets.~~ Done (phase 2).
3. ~~**The UI:** part colours on the spectrogram, a multi/part preset bar and hotkeys.~~ Done (phase 3).
4. ~~**Modulation:** 2 envelopes, 2 LFOs and an 8-slot matrix per part.~~ Done (phase 4).
5. ~~**The reference "Analog" engine:** proves the engine API end to end.~~ Done (phase 5).
6. ~~**Master FX:** chorus, delay, reverb, and sends per part.~~ Done (phase 6).
7. ~~**Ship:** presets, gallery, manual, icon and validation.~~ Done (phase 7, version 1.0.0).

The user's instruments come after that, one spec at a time (`docs/instruments/`).
