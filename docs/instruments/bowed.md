# Instrument: Bow

## Identity
- **Engine id** (lowercase, stable, never renamed): `bowed`
- **Display name** (short, for chips): `Bow`
- **One-line blurb** (shown as a tooltip): "A bowed string, violin to double bass: bow pressure, position and speed on a waveguide string with a wooden body"

## The sound
A bowed string made by a digital waveguide with a friction model, in the spirit of the classic bowed-string physical models: the rasp of the bow catching the string, the sawtooth-like Helmholtz tone, glassy sul ponticello near the bridge and soft flautando over the fingerboard, then the free ring when the bow lifts.
- **What it's for:** expressive solo lines (Legato), cello and bass lines, slow swells, and scratchy, unstable textures at the edge of the friction model.
- **Must never sound like:** a filtered sawtooth with a slow attack (the bow's noise and the unstable start are the point), a whistle at the wrong pitch, or a model that blows up at high pressure.

## How it works
- **The string:** two delay lines meeting at the bow point, one to the bridge and one to the nut (Position is the bow's distance from the bridge, as a fraction of the string). Each end reflects with a sign flip. The bridge end has a one-pole loss filter (Brightness), and the nut end a Thiran all-pass for the fractional length, so the note is in tune.
- **The bow:** each sample, the string's velocity at the bow point (the sum of the two incoming waves) is compared with the bow's speed. The difference goes through a friction curve, `(|Δv × s| + 0.75)^−4` clamped to 1, where the slope `s` comes from Pressure: light pressure slips (flautando), heavy pressure grips (scratchy). The result is injected into both delay lines.
- **Bow speed:** the engine's own bow envelope, per voice. At note start the speed rises from 0 to Speed over Bow-in; at key-up it falls to 0 over Lift. Rosin adds a little noise to the bow speed (the hair's grain).
- **Bite:** velocity adds a short pressure and speed burst at the start (about 40 ms), so a hard note starts with an accent, like a martelé stroke.
- **Free ring:** once the bow has lifted, the string rings on its own with the Ring T60 (the loop gain switches when the bow speed reaches 0).
- **The body:** 4 resonant peaks per size (`dsp::Svf` band-pass, in a `const` table), mixed by Body:
  - **Violin:** about 280, 460, 1000 and 2500 Hz;
  - **Viola:** the violin's peaks × 0.85;
  - **Cello:** × 0.45;
  - **Bass:** × 0.3.
  The choice changes the body only, never the pitch.
- **Output:** a DC blocker, then `dsp::soft_limit`. All filter states are flushed.
- **Expression comes from the matrix (D26):** presets route Wheel → Speed for swells, Pressure → Pressure for digging in, and LFO 1 → Pitch for vibrato. The engine never reads those controllers.
- **Delay length:** sized in `reset` for MIDI 24 at the sample rate. Both segments follow `ctx.note` per render call, ramped, and the bridge segment never goes below 2 samples (high notes with a large Position).

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | body | Body | Violin, Viola, Cello, Bass | Violin | | choice | the size of the wooden body (the pitch still follows the key) |
| 2 | pressure | Pressure | 0–1 | 0.5 | % | linear | how hard the bow presses: airy and soft to gritty and scratchy |
| 3 | position | Position | 0.02–0.3 | 0.12 | | linear | where the bow is: near the bridge (glassy) to over the fingerboard (soft) |
| 4 | speed | Speed | 0–1 | 0.6 | % | linear | how fast the bow moves: louder and brighter |
| 5 | bowin | Bow-in | 0.01–2 | 0.08 | s | log | how fast the bow gets up to speed when a note starts |
| 6 | lift | Lift | 0.01–2 | 0.15 | s | log | how fast the bow slows and leaves the string after key-up |
| 7 | ring | Ring | 0.1–10 | 1.5 | s | log | how long the string rings once the bow has lifted |
| 8 | bright | Brightness | 0–1 | 0.5 | % | linear | the string's loss: dull gut to bright steel |
| 9 | bodymix | Body amount | 0–1 | 0.7 | % | linear | how much of the wooden body you hear |
| 10 | rosin | Rosin | 0–1 | 0.2 | % | linear | the grainy noise of the bow hair |
| 11 | bite | Bite | 0–1 | 0.3 | % | linear | how much a hard key-press accents the start of the stroke |

## Per-voice behaviour
- **Note start:** the delay lines are cleared, and the bow starts at speed 0 and accelerates over Bow-in. The first periods are rough until the Helmholtz motion locks in, as with a real bow. The body filters keep their state.
- **Legato moves (D12):** both segments retune to the new note per render call, without a new attack: a finger change under the same bow. Solo presets use Legato with a very short glide.
- **Note release:** `release` starts Lift. When the bow has stopped, the string rings with the Ring T60. The part's amp envelope uses sustain 1 and a release of at least Lift + Ring.
- **Velocity:** besides loudness, it sets Bite (the accent at the start).
- **Pitch:** follows the keyboard. Very high Pressure can make the pitch drop or break into a raucous subharmonic, as on a real string; that is the edge of the model.

## Polyphony and CPU
- **Typical use:** 1 voice (Legato) for solo lines, up to 8 for a small section.
- **Budget:** two delay lines, a friction curve and 4 body filters per voice. Aim for 8 voices under 3 % of one M2 core at 48 kHz.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Solo Violin | Violin, Legato, Position 0.1, LFO 1 → Pitch (5.5 Hz, ±15 ct), Pressure → Pressure | lead |
| Cello | Cello body, warmer Brightness, slower Bow-in, Legato | new: `bowing` |
| Pizz Bass | Bass body, Bow-in and Lift at minimum, Bite 1, Ring 1.5 s: a short, plucked-sounding stroke | bass |
| Ponticello | Violin, Position 0.03, high Pressure: glassy and thin | lead |
| String Quartet | Viola, Poly, slow Bow-in and Lift, Rosin 0.3, reverb send | chords |

**New phrase `bowing`:** a slow mono line at 72 BPM in the cello's range (notes 36 to 60), 6 notes with two slurs and one 3 s held note, so the bow's start, the slurs and the free ring after the last note show in the spectrogram.

## Tests that prove it works
- **Pitch:** Violin, note 69 at the default Pressure measures 440 Hz ±3 cents. Bass body, note 28 measures 41.2 Hz ±3 cents.
- **Helmholtz spectrum:** Body amount 0, Position 0.12, note 57: harmonics 2 to 6 fall off at about 6 dB per octave (each within ±4 dB of `−20 × log10(n)` relative to the fundamental), as a sawtooth does.
- **Bow position:** Body amount 0, Position 0.25: harmonics 4 and 8 are at least 15 dB below their neighbours.
- **Pressure:** the spectral centroid rises with Pressure: at 0.2, 0.5 and 0.8 it increases each time by at least 10 %.
- **Speed:** Speed 0.9 is at least 6 dB louder than Speed 0.3.
- **Bow-in:** with Bow-in 0.3 s, the level reaches −3 dB of its steady state between 0.15 s and 0.6 s.
- **Lift and Ring:** after key-up with Lift 0.05 s, the string decays 60 dB within Lift + Ring ±20 %.
- **Body:** at note 55, the Cello body has at least 3 dB more energy below 300 Hz than the Violin body (same macros otherwise), and the Violin body more above 2 kHz.
- **Legato:** a move from note 64 to 66 settles at 66's frequency ±5 cents within 60 ms, with no step above the standard click threshold.
- **Stability:** every body, Pressure 1, Speed 1, Rosin 1, Position at both ends, notes 28 to 96, 10 s each: finite, below 0 dBFS, DC below −40 dB.
- **Determinism:** two renders with the same seed are identical.

## Open questions
- **Delayed vibrato** (a player starting a note straight and adding vibrato) needs a "via" route (an envelope scaling the LFO's depth), which the matrix doesn't have (D26). Presets use a fixed, small vibrato. Is that enough?
- Should there be sympathetic strings (the open strings ringing along)? It would be four more short loops per voice.
- A con sordino (mute) choice: a lower, darker body. One more macro, or a preset with low Body amount?
