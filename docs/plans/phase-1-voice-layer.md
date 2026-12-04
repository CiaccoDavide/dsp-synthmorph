# Phase 1: the voice layer (done)

**Goal:** a part plays like a real keyboard instrument: mono and legato modes, glide, expressive controllers and tuning.

## Scope
- **Play mode per part:** Poly / Mono / Legato.
  - Mono uses last-note priority and returns to the held note on release.
  - Legato does not retrigger the envelope.
- **Glide:** time in ms and a mode (Always / Legato only). Glide in pitch (semitones), with a linear ramp in note units.
- **Mod wheel (CC1), channel aftertouch and poly aftertouch:** add them to `Msg` and pass them to engines through `VoiceCtx` (`mod_wheel`, `pressure`). Smooth them.
- **CLAP note expressions and MPE:** per-note pitch (tuning), pressure and brightness.
  - In nih-plug these arrive as `NoteEvent::PolyTuning`, `PolyPressure` and so on, with `voice_id` / `note_id`. Route them to the matching voice through the allocator: add a `find(channel, note)` that skips released voices.
  - Report `MidiConfig::MidiCCs`. The `voice_id` must be carried through (`Msg::NoteOn { id }`) so the host can address a voice.
- **Tuning:** a global A4 (415–466 Hz). Keep a scale table hook (`[f32; 128]` note → semitone offset) for later.
- **Velocity curve per part:** soft, linear or hard.

## Files
- `synth-core`: `event.rs`, `voice.rs` (mono and legato logic), `part.rs`, `engine.rs` (`VoiceCtx` fields), and a new `glide.rs` if it helps.
- `plugin`:
  - `specs.rs`: new part params `mode`, `glide`, `glide_mode`, `vel_curve` and a global `tune`. Append them, then update `ids.txt`.
  - `lib.rs` (`to_msg`), the live app's `midi.rs` (`decode`), and `ui/layout.rs` (the Voice card gets Mode and Glide).

## Tests (in `synth-core/tests/`)
- Mono: playing C then E then releasing E returns to C with no new attack (measure the pitch and the envelope).
- Legato: the second note keeps the envelope level (no dip).
- Glide: the pitch at the midpoint of the glide time is about halfway, measured by FFT on a short window.
- The mod wheel reaches `VoiceCtx`. Test it with a test-only engine or the Sine's Tone macro routing.
- A4 = 432 makes note 69 measure 432 Hz.
- Poly aftertouch on one note doesn't affect another.
- `no_alloc` covers mono, legato and glide with a note storm.

## Acceptance
- The definition of done in phase 0.
- A demo screenshot of the Voice card.
- The `lead` phrase rendered with a mono glide preset and listened to (or its spectrogram looked at).

## Don't
- Don't put mono or legato logic in engines. It lives in the part and the allocator.
- Don't break the steal-without-clicks test.
