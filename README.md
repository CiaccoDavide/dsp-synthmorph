# Synthmorph

A multi-timbral software synthesizer. Eight parts, each on its own MIDI channel with its own instrument engine, mixed to stereo, with the live spectrogram of what you play as the centre of the window.

It runs as a **CLAP / VST3 instrument**, a **standalone app**, and a **live app** for any output device, MIDI keyboard or your computer keyboard.

> **Status: skeleton.** The engine, voices, parts, UI, presets and tools work, with one placeholder instrument (Sine). Real instruments are added one spec at a time. See [Roadmap](#roadmap).

![Synthmorph](docs/media/screenshot.png)

## Listen

Every sample is a MIDI phrase played through the real engine with a factory preset (`render_demos`). Click a picture to listen. More in the [gallery](docs/SAMPLES.md).

| Preset | Phrase | |
|---|---|---|
| **Init** | chords | [<img src="docs/media/init-chords.png" width="420">](docs/media/init-chords.mp3) |
| **Soft Organ** | chords | [<img src="docs/media/organ-chords.png" width="420">](docs/media/organ-chords.mp3) |
| **Sine Pluck** | arp | [<img src="docs/media/pluck-arp.png" width="420">](docs/media/pluck-arp.mp3) |
| **Wide Layer** | lead | [<img src="docs/media/layer-lead.png" width="420">](docs/media/layer-lead.mp3) |

## Features

- **8 parts.**
  - Each part has a MIDI channel (or omni), an engine, up to 32 voices, an amp envelope, level, pan and a bend range.
  - Layer parts on one channel or spread them across channels.
- **Engines.** One instrument per part, chosen from a list that grows. Each engine names up to 16 macro knobs.
- **Clean voices.**
  - Sample-accurate notes.
  - Click-free voice stealing.
  - Sustain pedal.
  - Smoothed level and pan.
- **The spectrogram.** A live log-frequency spectrogram of the output in three palettes (Magma, Aurora, Ember), with a hover readout.
- **Presets.** Factory and user presets (JSON in `~/Library/Application Support/Synthmorph/Presets`).
- **Play without a keyboard.** On-screen keys, plus the computer keys A W S E D F T G Y H U J K, with Z and X for octaves.

## Getting started

```sh
cargo run --release -p synthmorph_live            # play (default output, every MIDI input)
cargo xtask bundle synthmorph --release           # build target/bundled/Synthmorph.{clap,vst3,app}
scripts/install-macos.sh                          # install the plugins (after bundle-universal)
```

## Controls

| Card | Controls |
|---|---|
| **Parts** | The power dot, engine, channel, peak meter and active voices for each part. Click a row to edit that part. |
| **Engine** | The engine choice and its macros. Sine has Tone (adds the 2nd and 3rd harmonics) and Fine (±50 cents). |
| **Voice** | Attack, Decay, Sustain, Release, Voices (polyphony), Bend (pitch-bend range in semitones). |
| **Part** | Level (dB), Pan, Channel (Omni or 1–16). |
| **Master** | The output level. |
| Header | Preset menu with previous/next and Save; **Panic** silences everything. |

MIDI: notes, pitch bend, sustain (CC 64), and all notes off (CC 120 and 123).

## How it works

Each part sends its notes to a voice allocator, then to a per-voice amp envelope, then to its engine, and finally to level and pan. The parts are summed and scaled by the master level. The UI draws a spectrogram of the output computed on the audio thread, and talks to the engine only through atomics and lock-free rings. The details are in [docs/BLUEPRINT.md](docs/BLUEPRINT.md).

## Development

```sh
cargo test --workspace --release
cargo test -p synth-core --test no_alloc          # the audio thread never allocates
cargo clippy --workspace --all-targets --release
cargo run --release -p synthmorph_demos           # README samples
cargo run --release -p synthmorph_live -- --demo chords --preset "Wide Layer" --screenshot /tmp/s.png --after 3
```

Working with an agent? Start with [CLAUDE.md](CLAUDE.md) and [docs/prompts/00-kickoff.md](docs/prompts/00-kickoff.md).

## Project layout

```
crates/synth-core   DSP: voices, envelopes, engines, parts, the rack
crates/plugin       parameters, presets, demo phrases, the shared UI, CLAP/VST3 + standalone
crates/live         the live app (audio out, MIDI in, demo mode)
crates/demos        offline renderer for samples and the gallery
docs/               blueprint, decisions, phased plans, agent prompts, instrument specs
.claude/skills/     task recipes for agents
```

## Roadmap

1. The voice layer: mono, legato and glide; mod wheel and aftertouch; MPE; tuning.
2. The rack: splits, layers, mute and solo, part presets.
3. The UI: colour per part, multi presets, hotkeys.
4. Modulation: envelopes, LFOs and a matrix per part.
5. The first real engine: Analog.
6. Master effects: chorus, delay and reverb, with sends.
7. Release: presets, manual, validation.

Then the instruments, from the specs in [docs/instruments](docs/instruments/README.md).

## License

MIT
