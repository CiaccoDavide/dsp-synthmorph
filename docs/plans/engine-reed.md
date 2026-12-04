# Engine plan: Bellows (`reed`)

**Goal:** a free-reed engine for accordion, harmonica and harmonium: clipped-sine reeds with polyBLAMP, register switches, musette tuning in beats per second, a Pressure macro for the bellows, and the reed's onset. Spec: `docs/instruments/reed.md`.

## Before this plan
- **The `comp` phrase** comes with Drawbar (`docs/plans/engine-organ.md`). If Drawbar isn't built yet, Tango Reeds uses `chords` until `comp` exists.

## Scope
- **The reed:** `max(0, sin φ − c) / (1 − c)` with polyBLAMP at the clip corners (`dsp::blep::blamp`) and a DC-blocking one-pole high-pass. c from Bright, Pressure and Kind.
- **Registers:** a `const` table of 10 reed sets (L, M−, M, M+, H), up to 5 reeds per voice.
- **Musette:** M+ and M− detuned by ±Musette Hz, converted to a frequency offset per voice (not cents).
- **Pressure:** loudness above a speaking threshold, clip level, and a pitch sag of up to Sag × 30 cents. Ramped across each render call.
- **Speak:** a per-voice onset (amplitude, clip level and a 10 cent flat start settling over Speak) and an Air puff.
- **Kind:** the chamber per instrument: an accordion tone chamber (resonant `dsp::Svf` low-pass), harmonica hands (two `dsp::Svf` peaks) and a harmonium box (a peak and a low-pass), each deepened by Chamber. Harmonica Air is continuous.
- **Wear:** fixed per-reed offsets from a hash of key and reed index (no state).
- **Width:** equal-power pan per reed.
- **Reed phases** randomised in `start` from a hash of slot and key.
- **11 macros,** as in the spec.
- **New phrase `swell`:** three held chords with mod-wheel swells (`Msg::Control` with `Ctl::ModWheel`). Its test checks the wheel returns to 0.2 and every note ends.

## Files
- `engines/reed.rs`, `engines/mod.rs` (append `EngineKind::Reed`), `tests/reed.rs`.
- `demo.rs` (`swell` and its tempo), presets (5), `SAMPLES` and the docs (`docs/instruments/README.md` with the new phrase, `docs/BLUEPRINT.md`, `README.md`, `scripts/manual_modules.py` with a `<!-- BEGIN:engine:reed -->` block).

## Tests (write each before its code)
- The spec's tests:
  - pitch at notes 45, 69 and 93;
  - the register spectra (Bassoon, Piccolo, Organ, Tango);
  - musette beats constant in Hz on two notes;
  - pressure level and centroid;
  - pressure sag at Sag 1 and 0;
  - the Speak onset (centroid and flat start);
  - a fast Wheel → Pressure route with no clicks;
  - Wear repeatable per key;
  - aliasing at note 96;
  - stability across every Kind × Register, and silence at Pressure 0.
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Paris Musette, looked at.
- The 5 presets rendered, spectrograms looked at: on `swell`, the harmonics climb higher as the wheel rises; Paris Musette shows the waver as a steady flicker in every harmonic. **Listen to Paris Musette and Blues Harp:** they must sound like reeds, not like an organ.

## Don't
- Don't detune the musette reeds in cents.
- Don't read the mod wheel or pressure in the engine; Pressure is a macro, and presets route the controllers to it (D26).
- Don't add the left-hand chord buttons (an open question).
