# Instrument: Rip

## Identity
- **Engine id** (lowercase, stable, never renamed): `sync`
- **Display name** (short, for chips): `Rip`
- **One-line blurb** (shown as a tooltip): "Hard-sync leads and basses: a slave oscillator reset by the master, swept by its own envelope, with ring mod"

## The sound
The tearing, vocal sweep of a hard-synced oscillator, in the spirit of the classic sync leads of late-1970s polysynths and the sync basses that followed: a bright resonant peak that slides down the harmonics as the slave's pitch falls, while the note's pitch stays put.
- **What it's for:** screaming mono leads, biting basses, brassy stabs, and metallic, bell-like tones with ring mod.
- **Must never sound like:** the gritty aliasing of a naive synced oscillator (the reset is a hard edge and must be band-limited), or a sweep that steps or zippers.

## How it works
- **The master oscillator:** sets the pitch (the note's frequency). Its wave (saw or pulse) matters only when you hear it (Master) or ring-modulate with it (Ring); its wraps always drive the sync.
- **The slave oscillator:** Saw, Pulse (with Width) or Triangle, at the note + Sync + the sweep envelope, in semitones. Its frequency is clamped to 0.45 × the sample rate. Each time the master wraps, the slave's phase resets to 0 at the exact sub-sample point of the wrap.
- **Antialiased sync:** at each reset the slave's value jumps (and, for the triangle, its slope changes). The jump is corrected with a polyBLEP residual at the fractional position of the reset, and the slope change with a polyBLAMP, over the two samples around it. The slave's own wraps (when it is faster than the master) use the usual `dsp::blep` corrections. No oversampling.
- **The sweep envelope:** the engine's own attack–decay envelope (no sustain), started in `start`. It adds Sweep × envelope semitones to Sync. Vel → sweep scales Sweep by velocity: hard notes rip further.
- **The mix:** slave + Master × master + Ring × (master × slave) + Sub × a square an octave below the master (polyBLEP). A DC blocker follows (ring modulation makes DC).
- **The tone filter:** a `dsp::Svf` low-pass 12 dB at Tone, key-tracked at 50 % around C4, with Resonance. It is there to round off the top, not to sweep: the sync sweep is the timbre.
- **Drive:** a gain of 1 to 4 into `dsp::soft_limit`.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | wave | Wave | Saw, Pulse, Triangle | Saw | | choice | the slave's wave: the one you hear |
| 2 | width | Width | 0.05–0.95 | 0.5 | | linear | the pulse's width |
| 3 | sync | Sync | 0–48 | 12 | st | linear | how far the slave sits above the master: the peak in the harmonics |
| 4 | sweep | Sweep | −48–48 | 24 | st | linear | how far the envelope pushes Sync at the start of a note |
| 5 | sattack | Sweep attack | 0.001–2 | 0.001 | s | log | how long the sweep takes to rise |
| 6 | sdecay | Sweep decay | 0.01–5 | 0.4 | s | log | how long it takes to fall back to Sync |
| 7 | velsweep | Vel → sweep | 0–1 | 0.3 | % | linear | harder notes sweep further |
| 8 | mwave | Master wave | Saw, Pulse | Saw | | choice | the master's wave, for Master and Ring |
| 9 | master | Master | 0–1 | 0 | % | linear | how much of the master oscillator you hear |
| 10 | ring | Ring | 0–1 | 0 | % | linear | master × slave: metallic, bell-like |
| 11 | sub | Sub | 0–1 | 0 | % | linear | a square an octave below, for bass weight |
| 12 | tone | Tone | 200–20000 | 8000 | Hz | log | a low-pass to round off the top |
| 13 | reso | Resonance | 0–1 | 0.1 | % | linear | emphasis at the Tone cutoff |
| 14 | drive | Drive | 0–1 | 0 | % | linear | saturation: fatter and louder, then gritty |

## Per-voice behaviour
- **Note start:** both phases reset to 0 and the sweep envelope starts from 0. Phases start at 0 with a band-limited first edge, so the start never clicks.
- **Legato moves (D12):** no new sweep. Both oscillators glide; the slave's offset stays where the envelope is. Sync leads use Legato, so only the first note of a phrase rips.
- **Note release:** nothing. The sweep envelope has no release stage, and the part's amp envelope ends the note.
- **Velocity:** besides loudness, Vel → sweep scales the sweep depth.
- **Pitch:** follows the keyboard through the master. The slave follows the master plus Sync, so the sync peak moves with the key.

## Polyphony and CPU
- **Typical use:** 1 voice (Legato) for leads, 6 to 8 for stabs.
- **Budget:** three oscillators, a filter and an envelope per voice, about Analog's cost. Aim for 16 voices under 3 % of one M2 core at 48 kHz.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Sync Lead | Saw, Sync 7, Sweep 30, decay 0.5 s, Legato with glide, a little drive | lead |
| Rip Bass | Saw, Sync 12, Sweep 24, decay 0.15 s, Sub 0.5, Mono | bass |
| Rising Sync | Pulse, Sweep −24 with a 0.8 s attack: the peak climbs into the note | lead |
| Brass Stab | Saw, Sync 5, Sweep 18, decay 0.25 s, Master 0.4, Poly | chords |
| Ring Bell | Triangle, Sync 19, no sweep, Ring 0.8, a long part release | arp |

## Tests that prove it works
- **Pitch:** Sync 0, Sweep 0, note 69: 440 Hz ±1 cent. Sync 7.3 (not a whole number of harmonics): still 440 Hz ±1 cent, and every component off the harmonics of 440 Hz is at least 50 dB below the strongest harmonic.
- **The sweep:** Sync 12, Sweep 24, Sweep decay 0.3 s, note 45: the strongest harmonic above the fundamental is at index 6 or higher 20 ms in, and at index 3 or lower 1.5 s in.
- **Rising sweep:** Sweep −24 with a 0.5 s attack: the strongest harmonic index 400 ms in is lower than 20 ms in.
- **Antialiased sync:** note 84, Sync 30, Saw: components that are not harmonics of f0 are at least 50 dB below the strongest harmonic (a naive reset in the same test is at about −25 dB, which shows the test can fail).
- **Triangle sync:** the same at note 84 with Triangle, at least 55 dB.
- **No zipper:** a Sync macro ramped from 0 to 48 over 1 s by the matrix (an LFO route) has no step above the standard click threshold.
- **Sub:** Sub 1 puts a component at f0 / 2 within 12 dB of the fundamental. Sub 0: below −60 dB.
- **Ring and DC:** Ring 1, Master 0: the spectrum differs from Ring 0 (correlation below 0.9), and the DC level is below −40 dB.
- **Pulse width:** Pulse, Width 0.5, Sync 0: even harmonics at least 35 dB below the fundamental.
- **Legato:** in Legato, a second overlapping note doesn't restart the sweep (the strongest harmonic index doesn't jump up), and the pitch glides.
- **Bounded:** Drive 1, Resonance 1, Ring 1, Sub 1, every wave, notes 24 to 108: finite and below 0 dBFS.

## Open questions
- Should Sync track the key (less sync on high notes, so they don't get shrill), or is the Tone filter's key tracking enough?
- Should there be a second sweep envelope for the Tone cutoff, or is the matrix (Env 1 → Tone) enough? Presets can route it.
- A "soft sync" choice (the slave reverses instead of resetting) for a gentler sound: one more choice value later, append-only.
