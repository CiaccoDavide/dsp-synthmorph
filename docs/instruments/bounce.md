# Instrument: Bounce

## Identity
- **Engine id** (lowercase, stable, never renamed): `bounce`
- **Display name** (short, for chips): `Bounce`
- **One-line blurb** (shown as a tooltip): "Every note drops balls onto a tuned surface: bounces that speed up and settle"

## The sound
Each note drops one or more balls onto a small tuned object. Each impact rings the object at the note's pitch. The bounces get closer together and softer, like a ping-pong ball coming to rest: tok … tok .. tok . tk tk trrr.
- **One ball:** a natural accelerating rhythm that ends in a fast flutter.
- **Several balls,** dropped from slightly different heights: their accelerating rhythms interleave, in a shower of pings that thins out.
- **Surface:** wood blocks, glass, metal plates or a drum skin.
- **What it's for:** percussive arps and melodic percussion that play their own rhythm, falling-glass textures, playful effects and "physical" one-shots.
- **Must never sound like:** a delay line with feedback. Intervals must shrink geometrically, and the impacts' brightness must fall with their speed, not only their level.

## How it works
- **Physics per ball,** computed as impact times, not simulated per sample. Ball speed at the first impact is v₀ = √(2 g h), with g = Gravity and h = Height.
  - The note's start is the first impact, so a note always attacks on its note-on sample.
  - After impact n the ball leaves at eⁿ⁺¹ v₀, where e = Bounciness, and lands again after 2 eⁿ⁺¹ v₀ / g. So the intervals shrink by e each time and the impact speeds fall by e.
  - When the interval drops under 2 ms or the speed under 1e-4 × v₀, the ball **rolls**: a short low rumble (seeded noise, level Roll, fading over 0.3 s), then it rests.
- **Several balls:** ball b (of Balls) gets its height and bounciness scattered by Scatter, from values seeded from the slot, the note and b. All balls hit the same object.
- **Impacts:** each impact is a raised-cosine force pulse placed at its exact fractional time. Its width goes from 4 ms (soft) to 0.1 ms (hard), set by Hardness × the impact speed, so slower bounces are duller as well as quieter. Its amplitude is proportional to the impact speed.
- **The object:** a bank of 6 two-pole resonators per voice (one bank per channel). Their frequency ratios, relative levels and relative decays come from a `const` table per Surface:
  - **Wood:** a free bar (1, 2.76, 5.40, …), short highs;
  - **Glass:** a small plate, long, bright;
  - **Metal:** a thin plate, inharmonic, very long;
  - **Skin:** a membrane (1, 1.59, 2.14, …), heavily damped highs.
  Mode 1 is at the note. Ring sets mode 1's decay, and the others scale from it.
- **Output:** each ball has its own pan (seeded, spread by Width), and its pulses drive a left and a right copy of the resonator bank in proportion. The sum goes through the Tone one-pole and `soft_limit`.
- **Scheduling cost:** at most one impact per ball per millisecond (the roll threshold), so at most 8 impacts per 32-sample render call at 48 kHz.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | height | Height | 0.05–4 | 1 | m | log | how high the ball is dropped from: longer gaps and harder hits |
| 2 | gravity | Gravity | 1–100 | 9.81 | m/s² | log | stronger gravity makes everything faster and harder |
| 3 | bounce | Bounciness | 0.3–0.98 | 0.75 | | linear | how much speed survives each bounce: a few bounces or a long roll-off |
| 4 | balls | Balls | 1–8 | 1 | | int | how many balls drop per note |
| 5 | scatter | Scatter | 0–1 | 0.3 | % | linear | how different the balls are, so their rhythms interleave |
| 6 | surface | Surface | Wood, Glass, Metal, Skin | Wood | | choice | what the balls land on |
| 7 | ring | Ring | 0.02–5 | 0.4 | s | log | how long the surface rings after each hit |
| 8 | hardness | Hardness | 0–1 | 0.5 | % | linear | a soft rubber ball or a hard marble: duller or brighter hits |
| 9 | roll | Roll | 0–1 | 0.3 | % | linear | how loud the rumble is when the ball settles |
| 10 | catch | On release | Keep bouncing, Catch | Keep bouncing | | choice | Catch: letting go of the key catches the balls and the surface rings out |
| 11 | width | Width | 0–1 | 0.5 | % | linear | how far apart the balls land in stereo |
| 12 | tone | Tone | 200–16000 | 12000 | Hz | log | a low-pass on the output |

## Per-voice behaviour
- **Note start:** the resonators are cleared and every ball's schedule is set up from Height, Gravity, Bounciness and Scatter. The first impact of every ball is on the note-on sample, except that with Scatter above 0 balls 2 and up wait for a seeded 0–50 ms, so they don't flam into one hit.
- **Note release:** with Catch, no new impact is scheduled and the resonators ring out. With Keep bouncing, nothing changes.
- **Ending:** the engine can't tell the part a voice is done. After the balls rest the voice renders silence until the part's amp envelope ends. Presets use Sustain 1 and a Release long enough for the bounce, and the player lifts the key (see the plan).
- **Velocity:** loudness only (from the part). Presets route Velocity to Height, so harder notes bounce longer as well as louder.
- **Pitch:** the modes follow `ctx.note` per render call (ramped), so bend and glide retune the ringing surface. Height, Gravity and Bounciness are read at each impact, so modulating them reshapes the bounces still to come.

## Polyphony and CPU
- **Typical use:** 4 to 8 voices, 1 to 4 balls each.
- **Budget:** 12 two-pole resonators per voice (6 per channel), plus at most a few pulse shapes per call. 16 voices × 8 balls under 3 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Ping Pong | Wood, 1 ball, Bounciness 0.8, Hardness 0.7 | arp |
| Marble Drop | Glass, 3 balls, Scatter 0.4, Ring 1.2 s | hits (planned) |
| Steel Rain | Metal, 8 balls, Scatter 0.8, Height 0.3: a shower of pings over each chord | chords |
| Tom Rebound | Skin, 1 ball, Gravity 40, Bounciness 0.6, Catch | bass |
| Superball | Glass, 1 ball, Bounciness 0.95, Height 2: a long, slowly accelerating roll | lead |

## Tests that prove it works
- **First impact:** the first impact's onset is within 1 sample of the note-on sample.
- **Impact times:** Height 1 m, Gravity 9.81, Bounciness 0.75, Ring 0.05 s: the first 6 onsets are at 0, 0.6773, 1.1853, 1.5663, 1.8520 and 2.0663 s ±1 ms. (The first gap is 2 e v₀ / g with v₀ = 4.429 m/s.)
- **Geometric intervals:** for 10 bounces, each gap is Bounciness × the previous ±1 %.
- **Speed in level:** each impact's peak is 20 log₁₀ e ±1 dB below the previous one (Ring 0.05 s, Hardness 0).
- **Speed in brightness:** at Hardness 1, the spectral centroid of the 5th impact is at least 25 % below the 1st's.
- **Pitch:** every surface, note 57: mode 1 is at 220 Hz ±5 cents.
- **Surface modes:** for each surface, the 3 strongest peaks match the table's ratios ±10 cents.
- **Comes to rest:** Roll 0, Bounciness 0.75: no onset after the roll threshold, and the output is below −90 dBFS within 5 × Ring after the last impact.
- **Catch:** released at 1.0 s with Catch, there is no onset after 1.0 s and the decay follows Ring ±10 %. With Keep bouncing, the onsets match an unreleased note.
- **Several balls:** Balls 4, Scatter 0.5: at least 3× the onsets of one ball in the first 2 s, and no two onsets within 0.5 ms (no flams that cancel out).
- **Gravity scaling:** doubling Gravity divides every gap by √2 ±1 % (at fixed Height).
- **Stable and bounded:** Bounciness 0.98, Gravity 100, Height 0.05, 8 balls, every surface, Ring 5 s: 10 s finite and below 0 dBFS, and never more than 8 impacts per render call.
- **Determinism:** the same phrase renders identically twice.

## Open questions
- If Kit adds a way for an engine to say a voice is finished (`Instrument::finished`), Bounce should use it once the balls rest and the surface is quiet. Until then the voice holds its slot until the key is up and the amp envelope ends.
- Should the surface tilt, so balls drift and bounce in pitch (Doppler-like) as they roll away? It would cost a macro.
