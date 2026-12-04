# Instrument: Squelch

## Identity
- **Engine id** (lowercase, stable, never renamed): `acid`
- **Display name** (short, for chips): `Squelch`
- **One-line blurb** (shown as a tooltip): "A one-oscillator bassline synth with a screaming resonant filter, accent and slide"

## The sound
The rubbery, squelchy acid bassline, in the spirit of the Roland TB-303 and the records it made famous (Phuture's "Acid Tracks", early Chicago and Detroit acid house).
- **Character:** the filter resonance sings and "wows" on accented notes. Slid notes glide without retriggering.
- **What it's for:** monophonic basslines and leads, played from a sequencer.
- **Must never sound like:** a smooth, polite, modern low-pass. At high resonance it should squeal but never self-oscillate into a pure sine that drowns the oscillator.

## How it works
- **One oscillator:** a polyBLEP saw or square (`dsp::blep`). The square is not a 50 % pulse: it's a saw passed through a waveshaper, giving a slightly asymmetric square with a sloped top, as on the original.
- **Filter:** a four-pole diode-style low-pass with about 18 dB/oct effective slope. Build it from `dsp::Ladder`, with:
  - a one-pole high-pass (about 100 Hz) in the feedback path, so resonance thins the bass instead of booming;
  - unequal stage gains.
  Resonance is clamped below self-oscillation.
- **Envelope:** one decay-only envelope (`Envelope` with attack 0, sustain 0). It drives the filter, adding Env mod × env octaves to Cutoff.
- **Accent:** a note with velocity ≥ the Accent threshold is accented. An accented note:
  - adds a fixed short decay (about 200 ms) to the filter, scaled by Accent;
  - is louder by Accent × 6 dB. The engine does this, because the part's velocity curve would scale every note;
  - charges an accent "sweep" level held in engine-wide state. Consecutive accents push the cutoff higher (the "wow"); it decays over about 1 s without accents.
- **Slide:** the part's Legato mode with glide (Glide mode: Legato) gives the slide. The engine doesn't retrigger its filter envelope on a legato note. It knows a note is legato because `start` is not called for it: the part moves the voice.
- **Output:** a gentle `soft_limit` drive stage after the filter.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | wave | Wave | Saw, Square | Saw | | choice | the oscillator shape |
| 2 | tune | Tune | −12–12 | 0 | st | linear | coarse tuning |
| 3 | cutoff | Cutoff | 40–8000 | 400 | Hz | log | the filter's base cutoff |
| 4 | reso | Resonance | 0–1 | 0.6 | % | linear | the squeal |
| 5 | envmod | Env mod | 0–1 | 0.5 | % | linear | how far each note's envelope opens the filter (up to 5 octaves) |
| 6 | decay | Decay | 0.05–3 | 0.4 | s | log | the filter envelope's decay on normal notes |
| 7 | accent | Accent | 0–1 | 0.6 | % | linear | how much accented notes jump in level, brightness and sweep |
| 8 | accvel | Accent at | 1–127 | 100 | vel | int | the velocity at or above which a note counts as accented |
| 9 | drive | Drive | 0–1 | 0.2 | % | linear | saturation after the filter |
| 10 | keytrack | Keytrack | 0–1 | 0.25 | % | linear | the cutoff follows the note |

## Per-voice behaviour
- **Note start:** the oscillator phase is free-running per voice (no reset), as on the hardware. `start` triggers the filter envelope and computes the accent from the velocity.
- **Legato note:** `start` isn't called, so the filter envelope doesn't retrigger and only the pitch glides (the slide).
- **Note release:** nothing. The filter envelope is decay-only and the part's amp envelope ends the note. Presets use sustain 1 and a short release.
- **Velocity:** only through Accent. Below the threshold, velocity changes nothing in the engine; the part's velocity curve still sets loudness, so presets use the Hard curve or a flat one.
- **Pitch:** follows the keyboard.

## Polyphony and CPU
- **Typical use:** Mono or Legato, 1 voice, but it must work polyphonically too.
- **Budget:** under Analog per voice.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Acid Line | The classic: saw, high resonance, half env mod, accents squeal | new: `acid` (16th-note line with accents and slides) |
| Square Acid | Square wave, lower resonance, rounder and darker | acid |
| Rubber Bass | Low resonance, short decay, no accents: a plain, tight bass | bass |
| Acid Scream | Maximum resonance and drive with a high Accent: lead territory | acid |

**New phrase `acid`:**
- a 2-bar sixteenth-note pattern at 130 BPM, over two octaves;
- accents (velocity 120) on about 1 in 4 notes, other notes at velocity 80;
- 3 slides, as overlapping notes;
- looped twice.

## Tests that prove it works
- **Pitch:** with resonance 0 and the filter fully open, note 45 measures 110 Hz ±1 cent with the saw.
- **The square is asymmetric:** its 2nd harmonic is within 30 dB of the fundamental. A 50 % pulse would have essentially none.
- **Slope:** with resonance 0, the response one octave above the cutoff is −15 to −21 dB (an 18 dB/oct character, not 24).
- **Resonance is bounded:** at maximum resonance with no input (the oscillator is muted in a test-only path, or a 0-level note), the filter doesn't self-oscillate above −60 dB.
- **Accent:** two identical notes, at velocities 99 and 100 (threshold 100):
  - the accented one is louder by Accent × 6 dB ±1 dB;
  - its spectral centroid is higher.
- **Accent sweep:** four accented notes in a row have a rising peak cutoff (the centroid rises note by note). After 2 s without accents the sweep is back to rest.
- **Slide:** in Legato with glide, a second overlapping note shows no filter envelope retrigger (the centroid doesn't jump up), and the pitch glides.
- **Drive** at maximum stays below 0 dBFS after `soft_limit`.

## Open questions
- Should Accent at be a macro, or a fixed velocity of 100 (saving a knob)?
- Is a built-in step sequencer wanted later? That's not an engine feature: it would be its own plan.
