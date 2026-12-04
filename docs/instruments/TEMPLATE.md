# Instrument: <Name>

> Copy this file to `docs/instruments/<id>.md` and fill it in. Delete the hints in *italics*. Write "unknown" where you don't know yet, and the agent will ask.

## Identity
- **Engine id** (lowercase, stable, never renamed): *e.g. `fm`*
- **Display name** (short, for chips): *e.g. `FM`*
- **One-line blurb** (shown as a tooltip): *e.g. "Four-operator FM: bells, e-pianos, metallic basses"*

## The sound
*What should it sound like? Name reference instruments or records. What is it for (bass, pads, keys, percussion)? What must it never sound like?*

## How it works
*The synthesis method and its signal flow, in words or a small diagram. For example: "4 sine operators, algorithm choice of 8, operator 4 has feedback, each operator has its own envelope". If it uses samples or tables, say where they come from and how big they are.*

## Controls (macros, at most 16)
*One row per user control. The part already provides amp ADSR, level, pan, voices, bend range and (from phase 4) modulation, so don't repeat them.*

| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | *ratio2* | *Ratio 2* | *0.5–16* | *2* | *×* | *choice/int/linear/log* | *frequency ratio of operator 2* |

## Per-voice behaviour
- **Note start:** *phase reset or free-running? Random detune?*
- **Note release:** *does the engine react to release (own envelopes, release samples)?*
- **Velocity:** *besides loudness (which the part does), does velocity change the timbre?*
- **Pitch:** *does it follow the keyboard? Any fixed-pitch mode (drums)?*

## Polyphony and CPU
*Typical voices, and a CPU budget if any (for example "16 voices under 5% of one core at 48 kHz").*

## Presets to ship (4–6)
| Name | Description | Demo phrase (chords / bass / lead / arp / new) |
|---|---|---|
| | | |

## Tests that prove it works
*Measurable checks, beyond the standard pitch, level, release, no NaN and no allocation. For example "ratio 2 puts a sideband at f0 × 3", "decay 0 makes a click under 5 ms", "aliasing below −60 dB at 4 kHz".*

## Open questions
*Anything you are unsure about.*
