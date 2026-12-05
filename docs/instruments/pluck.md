# Instrument: Strand

## Identity
- **Engine id** (lowercase, stable, never renamed): `pluck`
- **Display name** (short, for chips): `Strand`
- **One-line blurb** (shown as a tooltip): "A plucked string: guitar, harp, koto and kalimba-like tones from a delay-line model"

## The sound
Plucked strings, made by the Karplus–Strong / digital-waveguide method:
- nylon and steel guitars;
- harp, harpsichord-ish, koto and shamisen-ish;
- muted palm-mutes;
- bright, metallic plucks.

It's for arpeggios, plucked chords, picked basslines and percussive melodic lines. It must never sound out of tune on high notes (fractional delay is a must), or like a buzzing comb filter with no body.

## How it works
- **Excitation:** a short burst into a delay line one period long.
  - **Noise or a shaped pulse,** mixed by Pick.
  - **Pluck position:** a comb cuts the harmonics at multiples of 1/position, so near the bridge sounds bright and thin, and the middle sounds round. It sits on the string's output, delayed by position × the true period, so the notches land exactly (D42).
  - **Pick hardness:** a one-pole low-pass on the burst, opened by velocity.
- **The loop:** a delay line with a Thiran all-pass for the fractional part, so tuning is exact. In the loop:
  - a one-pole loss filter (an f² law, D42), whose brightness and decay set how fast high harmonics die (Damping) and how long the note rings (Sustain, as a T60 in seconds, converted to the loop gain per note);
  - an optional all-pass for stiffness (inharmonicity), which makes it metallic and piano-like.
- **Body:** a small fixed set of 3 resonant peaks (about 100, 220 and 420 Hz for a guitar-like box) on the voice output, mixed by Body.
- **Mute:** key-up drops the loop gain to a short T60 (the Release macro), like lifting a finger.
- **Delay length:** sized in `reset` for the lowest note (MIDI 24) at the sample rate.
- **Pitch bend:** the delay length follows `ctx.note` per render call, ramped to avoid zipper noise.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | pick | Pick | 0–1 | 0.3 | % | linear | noise (0) to a smooth pulse (1): a scratchy or soft attack |
| 2 | position | Position | 0.05–0.5 | 0.15 | | linear | where the string is plucked: near the bridge is bright, the middle is round |
| 3 | hardness | Hardness | 0–1 | 0.5 | % | linear | brightness of the pluck; harder notes are brighter still |
| 4 | damping | Damping | 0–1 | 0.4 | % | linear | how fast high harmonics fade relative to the fundamental |
| 5 | sustain | Sustain | 0.1–20 | 3 | s | log | how long a held note rings (T60) |
| 6 | release | Mute | 0.01–1 | 0.08 | s | log | how fast a released note is muted |
| 7 | stiffness | Stiffness | 0–1 | 0 | % | linear | makes overtones sharp: metallic, bell-like strings |
| 8 | body | Body | 0–1 | 0.3 | % | linear | the wooden box resonance |
| 9 | detune | Detune | 0–10 | 0 | ct | linear | adds a second, detuned string (course doubling: 12-string, koto) |

## Per-voice behaviour
- **Note start:** the delay line is cleared and refilled with the excitation (no leftover energy from the last note on that slot). The body filters keep their state, so repeats overlap naturally.
- **Note release:** `release` switches the loop to the Mute decay. The part's amp envelope stays at sustain 1, with a release a little longer than Mute.
- **Velocity:** changes the brightness of the pick (filter cutoff on the excitation) as well as the loudness.
- **Pitch:** follows the keyboard, with exact tuning thanks to the all-pass fractional delay.

## Polyphony and CPU
- **Typical use:** 8 to 16 voices.
- **Budget:** cheaper than Analog per voice (a delay line, three small filters). The second string doubles the loop cost.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Nylon | Soft pulse pick, middle position, body on: a classical guitar | arp |
| Steel Pick | Noisy pick near the bridge, long sustain: an acoustic steel string | chords |
| Harp | Very soft pick, long sustain, no body | arp |
| Koto | Detune on, bright position, a medium sustain | lead |
| Muted Bass | Short sustain, dark, Mono: a picked, palm-muted bass | bass |
| Kalimba | High stiffness, short sustain, no body: a metallic tine | arp |

## Tests that prove it works
- **Pitch:** note 69 measures 440 Hz ±1 cent, and so do notes 96 and 108. This is where the integer-only Karplus–Strong fails.
- **Sustain:** with Damping 0, a note decays 60 dB within Sustain ±15 %.
- **Damping:** with Damping 0.8, the 5th harmonic decays at least 3× faster than the fundamental.
- **Pluck position:** at position 0.25, harmonics 4 and 8 are at least 20 dB below their neighbours (the comb notch).
- **Stiffness:** at Stiffness 1, the 10th partial lies at least 30 cents above 10 × f0. At Stiffness 0, it's within 5 cents.
- **Mute:** key-up silences the note to −60 dB within Mute ±20 %.
- **Clean restart:** the same slot replaying a different note has no energy at the old pitch 10 ms after start.
- **Stability:** Sustain at maximum with Damping at 0 stays finite and below 0 dBFS over 30 s (the loop gain never reaches 1).

## Open questions
- None left: the body stays a fixed guitar-like set of three peaks, and strumming stays out of the engine (D42).
