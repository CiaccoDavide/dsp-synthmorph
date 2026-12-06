# Instrument: Sympathy

## Identity
- **Engine id** (lowercase, stable, never renamed): `sympathy`
- **Display name** (short, for chips): `Sympathy`
- **One-line blurb** (shown as a tooltip): "Resonator notes that ring each other: chords bloom on shared harmonics, clashes buzz"

## The sound
Every note is a bank of tuned resonators, like a string with its harmonics. Notes held together excite each other's matching partials, the way the open strings of a sitar, a harp or a piano with the pedal down ring along.
- **Consonant chords bloom:** in a fifth or an octave, the shared harmonics swell after the attack and the chord gets fuller as it holds.
- **Dissonances buzz:** in a second or a tritone, near-miss partials beat against each other, and Buzz turns the beating into a sitar-like rasp.
- **A single note is plain:** a clean plucked, struck or bowed string with no coupling at all.
- **What it's for:** harp and zither chords, sitar-like drones, bowed pads that grow, and keys that reward voicing.
- **Must never sound like:** a reverb or a chorus. The bloom must follow the harmony: a fifth and a minor second must sound clearly different.

## How it works
- **Each voice is a resonator bank:** Partials (4 to 16) two-pole resonators at f0 × k × √(1 + B k²), where B comes from Stretch (0 to 0.001).
  - Each resonator is normalised to a peak gain of 1 at its centre, so a sine of amplitude *a* at its frequency gives *a* out.
  - The fundamental rings for Decay (T60). Damping shortens partial k by a factor of 1 + Damping × (k − 1).
- **Exciters** (Exciter), into every resonator of the voice:
  - **Pluck:** a noise burst of 2 to 20 ms, low-passed by Hardness;
  - **Strike:** a raised-cosine mallet pulse whose width is set by Hardness;
  - **Bow:** continuous low-passed noise while the key is held.
  Velocity raises Hardness by up to +0.3, so hard notes are brighter.
- **Each voice publishes its state:** after each render call it writes its f0 and a 10 ms envelope follower of each resonator's amplitude into its own slot of engine-wide state.
- **Sympathetic drive:** for each of its resonators k, a voice looks at the other voices' snapshots. It picks the one partial (other voice u, partial j) with the largest A × w, where:
  - A is the amplitude of that partial;
  - w = exp(−(Δcents / Reach)²), and Δcents is the distance between the two partials.
  A per-resonator phasor runs at that partial's frequency, f_uj. The resonator is driven with Coupling × 0.9 × A × w × sin(phasor).
  The resonator answers at f_uj and rings at its own f_vk, so near-misses beat at |f_uj − f_vk|. That beating is the buzz.
- **Why order doesn't matter (D35):** the part renders voice by voice through a whole chunk, so reading another voice's newest values would depend on slot order. Instead, in `begin_chunk` the engine copies every busy slot's published state into a snapshot; during the chunk, voices read only the snapshot. Voices hear each other one chunk late (about 10 ms at a 512-sample block), whatever their order. Slots that `busy` marks as not sounding are left out of the snapshot, so an ended or stolen voice stops coupling at the next chunk.
- **Buzz:** a one-sided soft bridge (jawari) on the voice's sum: `x − Buzz × soft_limit(max(0, x − 0.3))`. It turns beating into bright, rasping bursts.
- **Output:**
  - partials go left and right by Width (odd ones a little left, even ones a little right);
  - then a one-pole Tone low-pass;
  - then `soft_limit`.
- **Bounded:** each resonator takes only its single best match (a max, not a sum), and the drive gain is at most 0.9 into unity-peak resonators. So the loop gain between any two voices stays below 1, whatever the number of voices or the chord.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | exciter | Exciter | Pluck, Strike, Bow | Pluck | | choice | how each note is set ringing |
| 2 | hardness | Hardness | 0–1 | 0.5 | % | linear | how bright the attack is |
| 3 | partials | Partials | 4–16 | 12 | | int | how many harmonics each note has |
| 4 | decay | Decay | 0.2–20 | 4 | s | log | how long the fundamental rings |
| 5 | damping | Damping | 0–1 | 0.3 | % | linear | how much faster the high partials die |
| 6 | stretch | Stretch | 0–1 | 0.1 | % | linear | stretches the partials upward, like a stiff string |
| 7 | coupling | Coupling | 0–1 | 0.5 | % | linear | how strongly held notes ring each other |
| 8 | reach | Reach | 1–100 | 15 | ct | log | how close two partials must be to ring each other |
| 9 | buzz | Buzz | 0–1 | 0.1 | % | linear | a sitar-like bridge that makes clashes rasp |
| 10 | damper | Damper | 0.05–5 | 0.3 | s | log | how fast a note dies once released |
| 11 | tone | Tone | 200–16000 | 9000 | Hz | log | a gentle low-pass on the output |
| 12 | width | Width | 0–1 | 0.5 | % | linear | spreads odd and even partials across the stereo field |

## Per-voice behaviour
- **Note start:** the resonators are cleared, and the exciter fires. The bloom from other held notes arrives one chunk later (about 10 ms at a 512-sample block).
- **Note release:** the Bow stops. Over 20 ms the resonators' decay ramps to Damper. With the sustain pedal down, release comes only when the pedal lifts, so the pedal works like a piano's: everything rings and couples.
- **Velocity:** besides loudness, it raises Hardness (brighter attack).
- **Pitch:** follows `ctx.note`, including glide and bend. The published f0 moves with it, so bending one note into tune with another makes their partials bloom.
- **Legato:** the voice moves without `start`, so the resonators keep ringing at the old pitch's energy while they retune. There's no new pluck.

## Polyphony and CPU
- **Typical use:** 6 to 12 voices; the effect needs chords.
- **Budget:** per voice, 16 resonators and 16 phasors per sample. The partner search is 16 × 16 × (live voices − 1) distance checks per piece, done in log-frequency with a cut-off once Δcents > 3 × Reach. 12 voices under 8 % of one M2 core.
- **Memory:** the published state and the snapshot are SLOTS × 17 floats each, sized in `reset`.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Open Strings | Pluck, Decay 6 s, Coupling 0.7, Reach 10 ct: a harp-like chord that blooms on its shared harmonics | chords |
| Tanpura | Bow, Buzz 0.6, Reach 25 ct, Damper 2 s: a buzzing drone that swells | drone |
| Pedal Down | Strike, Stretch 0.3, Coupling 0.5: a felt piano with the pedal held, notes ringing each other | arp |
| Rub | Pluck, Coupling 1, Reach 60 ct, Buzz 0.3: clusters rasp and beat | new: `rub` |
| Steel Bass | Strike, 8 partials, Decay 2 s, Mono: a clean, stiff bass (no coupling in Mono) | bass |

**New phrase `rub`:** a held C4, then D♭4, G4 and B4 added one by one every 1.75 s, so the spectrogram shows the clash (C–D♭), the bloom (C–G) and the beat (B–C) in turn.

## Tests that prove it works
- **Pitch:** note 57 (Pluck, Stretch 0) measures 220 Hz ±3 cents.
- **One note is not coupled:** a single held note renders sample-identically with Coupling 0 and Coupling 1.
- **Shared harmonics bloom:**
  - **Setup:** a fifth (notes 48 and 55), Decay 8 s, Reach 15 ct, measured over 1 to 2 s.
  - **Shared partial:** at 392 Hz (C3's 3rd partial is G3's 2nd), Coupling 1 gives at least 6 dB more than Coupling 0.
  - **Unshared partial:** at 261.6 Hz (C3's 2nd), the level changes by less than 1 dB.
- **Clashes beat:**
  - **Setup:** a minor second (60 and 61), Reach 100 ct, Coupling 1.
  - **Check:** the output's RMS envelope (5 ms windows, over 1 to 3 s) has a 15.6 Hz component (±2 Hz) at least 10 dB above the same measure for a fifth (60 and 67).
- **Buzz:** on one note, Buzz 1 raises the energy above 4 kHz by at least 6 dB over Buzz 0.
- **Order-free:**
  - an engine-level unit test calls `begin_chunk` and then renders two voices through 20 chunks in the order (0, 1), and again in the order (1, 0): the buffers are identical;
  - a part-level test plays the same chord twice, with the notes started in opposite orders (so they land in different slots): the partial levels at 1.5 s agree within 0.2 dB.
- **Block size:** a fifth rendered with `max_block` 64 and 1024 has the 392 Hz level at 2 s within 0.5 dB.
- **Ended voices stop coupling:** after a coupled note's voice ends (`busy` false), the other voice's drive from it is zero from the next chunk (test hook on the drive sum).
- **Damper:** on a single note, after release, the T60 measured on the fundamental is Damper ±15 % (Damper 0.3 s and 2 s).
- **Bounded:** 8 voices on the same note, Coupling 1, Reach 100, Decay 20 s, Bow, Buzz 1: 20 s with no NaN and the peak below 0 dBFS. The level at 15 to 20 s is not above the level at 5 to 10 s (no runaway).
- **Determinism:** the same phrase renders identically twice.

## Open questions
- **The lag at large host blocks:** voices hear each other one chunk late, so at 4096-sample blocks the bloom arrives about 85 ms late. Is that acceptable, or should the part render in sub-chunks of at most 512 samples?
