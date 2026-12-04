# Instrument: Snap

## Identity
- **Engine id** (lowercase, stable, never renamed): `clav`
- **Display name** (short, for chips): `Snap`
- **One-line blurb** (shown as a tooltip): "A struck-string keyboard with pickups: bright funk clav, muted plucks and a thump on key-up"

## The sound
The amplified clavichord of 1970s funk and soul, in the spirit of the Hohner Clavinet D6, as on Stevie Wonder's "Superstition", Bill Withers' "Use Me" and Herbie Hancock's "Chameleon".
- **Character:** a short, bright, percussive string with a nasal, woody edge from the pickups. A dull "thump" sounds when the key lets go, and it's part of the rhythm. A wah pedal often sits on top.
- **What it's for:** funk riffs, staccato comping, clipped basslines and muted, plucky arpeggios.
- **Must never sound like:** a guitar (too much body, too long a sustain), a buzzy saw through a filter, or a key-up that clicks instead of thumps.

## How it works
- **The string:** a waveguide loop, as in Strand: a delay line one period long, a first-order Thiran all-pass for exact tuning, and a two-tap loss filter. The loop gain comes from the Sustain T60. The loss filter is bright: a clav's harmonics ring almost as long as its fundamental. The delay is sized in `reset` for MIDI 24 at the sample rate.
- **The tangent strike:** a metal tangent hits the string near one end and stays pressed while the key is down.
  - Modelled as a short, one-sided pulse, 0.3 ms (hard) to 1.5 ms (soft) wide, from Hardness × velocity, through a one-pole low-pass.
  - It's injected at the tangent end, so the attack is very bright.
- **Pickups:** two pickups read the string at different points.
  - Each is a comb on the loop signal, y = x[n] − x[n − p·N], with N the period in samples.
  - **Upper** (p = 1/9) is bright, with a notch at the 9th harmonic.
  - **Lower** (p = 1/5) is rounder, with a notch at the 5th.
  - **Both** adds them; **Thin** subtracts them (out of phase), which cancels the low end and leaves a hollow, nasal sound.
- **Mute:** the felt strip that presses on the strings. It shortens the T60 towards 0.15 s and adds high-frequency loss in the loop.
- **Key-up (the yarn and the thump):**
  - `release` switches the loop to the Damp T60, as the yarn damper catches the string;
  - the tangent leaving the string injects a negative, low-passed pulse into the loop;
  - a 15 ms burst of noise low-passed at 400 Hz is added, both scaled by Thump;
  - Thump at 0 gives a clean, quick mute.
- **Drive:** an asymmetric soft clip after the pickups, like a small amp pushed a little.
- **Tone:** four fixed EQs from `dsp::Svf`, like the instrument's rocker switches.
  - **Soft:** low-pass at 1.5 kHz.
  - **Medium:** low-pass at 3 kHz.
  - **Treble:** high-pass at 200 Hz and low-pass at 6 kHz.
  - **Bright:** high-pass at 400 Hz with a +6 dB peak at 3 kHz.
- **Wah:** an `Svf` band-pass at Q 4 from 350 Hz to 2.45 kHz (Wah), blended in by Wah amt. Presets route Wheel → Wah (a pedal) or Env 1 → Wah (an auto-wah) through the matrix. At Wah amt 0 it's bypassed.
- **Output:** `dsp::soft_limit`.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | pickup | Pickup | Upper, Lower, Both, Thin | Upper | | choice | which pickup you hear: bright, round, full, or hollow (out of phase) |
| 2 | tone | Tone | Soft, Medium, Treble, Bright | Treble | | choice | the tone switches: dark to cutting |
| 3 | mute | Mute | 0–1 | 0 | % | linear | the felt strip: from ringing to a short, dead pluck |
| 4 | sustain | Sustain | 0.3–8 | 2.5 | s | log | how long a held note rings with Mute at 0 (T60) |
| 5 | hardness | Hardness | 0–1 | 0.6 | % | linear | how sharp the tangent's strike is; harder notes are sharper still |
| 6 | thump | Thump | 0–1 | 0.5 | % | linear | the dull knock when a key is let go |
| 7 | release | Damp | 0.01–0.3 | 0.04 | s | log | how fast the yarn stops a released note |
| 8 | drive | Drive | 0–1 | 0.2 | % | linear | amp grit |
| 9 | wah | Wah | 0–1 | 0.5 | % | linear | the wah pedal's position, heel to toe |
| 10 | wahamt | Wah amt | 0–1 | 0 | % | linear | how much wah: 0 is off |

## Per-voice behaviour
- **Note start:** the delay line is cleared and the strike pulse injected (no leftover energy from the slot's last note). The Tone and Wah filters keep their state.
- **Note release:** `release` starts the yarn damping and the thump. The part's amp envelope uses sustain 1 and a release of about 0.25 s, longer than Damp plus the thump, so the engine shapes the end. That's a constraint: the engine can't end the voice itself, so a part release shorter than the thump would cut it.
- **Velocity:** loudness through the part, and the strike: harder notes give a narrower pulse, so a brighter attack.
- **Pitch:** follows the keyboard with exact tuning (Thiran). Bend ramps the delay length per render call. Pressing harder raises a real clav's pitch slightly: presets route Pressure → Pitch (+0.0125, about +15 cents) in the matrix.

## Polyphony and CPU
- **Typical use:** 6 to 10 voices: riffs and short chords.
- **Budget:** a delay line, two comb taps, four small filters and a clip per voice. As cheap as Strand; 16 voices under 3 % of one M2 core at 48 kHz.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Funk Clav | Upper, Treble, Mute 0.15, Thump 0.6, Pressure → Pitch | new: `funk` |
| Auto Wah Clav | Lower, Bright, Wah amt 0.8, Env 1 (decay 0.25 s) → Wah, Wheel → Wah | new: `funk` |
| Muted Snap | Lower, Soft, Mute 0.7, Thump 0.3: short, woody plucks | arp |
| Clav Bass | Lower, Medium, Sustain 1.5 s, Mono | bass |
| Thin Clav | Thin, Bright, Drive 0.4: the hollow, cutting rhythm sound | chords |

**New phrase `funk`:** a one-bar sixteenth-note riff at 100 BPM around E minor: staccato notes, ghost notes at velocity 0.3 and two-note stabs, played four times, with gaps so the key-up thump is heard.

## Tests that prove it works
- **Pitch:** Mute 0: notes 69 and 96 measure 440 Hz and 2093 Hz ±1 cent.
- **Pickups:**
  - on note 45, Upper puts the 9th harmonic at least 20 dB below the mean of the 8th and 10th;
  - Lower puts the 5th at least 20 dB below the mean of the 4th and 6th;
  - Thin's fundamental is at least 8 dB below Both's.
- **Sustain:** Mute 0: a held note 57 decays 60 dB within Sustain ±15 %.
- **Mute:** at Mute 1, the T60 is at most 0.2 s. At Mute 0.5, it lies between the Mute 0 and Mute 1 values.
- **Tone:** on note 57, Bright's spectral centroid is at least an octave above Soft's.
- **Velocity:** the centroid at velocity 1 is at least half an octave above velocity 0.3, after level normalisation.
- **Thump:**
  - with key-up at 1 s, Thump 1 puts at least 12 dB more energy in 50–400 Hz in the 30 ms after key-up than Thump 0;
  - with Thump 0, the key-up shows no step above the click threshold;
  - either way, the note is below −60 dB within 0.12 s of key-up at Damp 0.04.
- **Wah:**
  - on note 40, Wah amt 1: the spectral peak sits at 350 Hz ±15 % at Wah 0, and at 2.45 kHz ±15 % at Wah 1;
  - Wah amt 0 matches the bypassed output within −100 dB.
- **Clean restart:** the same slot replaying a different note has no energy at the old pitch 10 ms after the start.
- **Stability:** Sustain 8, Mute 0, Drive 1 and Wah amt 1: finite and below 0 dBFS over 30 s.

## Open questions
- The real instrument's pickup and tone switches give more combinations than the 4 + 4 here. Are 4 pickup settings and 4 tone settings enough?
- Should the wah live in the engine, or would a per-part insert effect be better (so other engines get it too)? It's in the engine here because the master FX are sends.
- Strand and Snap share the string loop. Which builds first, and should the loop move to `dsp/string.rs`?
