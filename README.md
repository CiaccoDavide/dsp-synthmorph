<img src="assets/icon/icon-256.png" alt="Synthmorph icon" width="128">

# Synthmorph

A multi-timbral software synthesizer. Eight parts, each on its own MIDI channel with its own instrument engine, mixed to stereo, with the live spectrogram of what you play as the centre of the window.

It runs as a **CLAP / VST3 instrument**, a **standalone app**, and a **live app** for any output device, MIDI keyboard or your computer keyboard.

**Version 1.0.0**, plus the engines added since (see the [changelog](CHANGELOG.md)): Analog, Opal (FM), Strand (plucked string), Prism (additive), Glyph (pictures on the spectrogram), Drawbar (tonewheel organ), Squelch (acid bassline), Chorale (a singing formant voice), Tine (electric piano), Kit (analog drum machine), Hollow (modal objects: wood, glass and metal), Swarm (a flock of oscillators per note), Orbit (a chaotic attractor tamed to the note), Velvet (a 1970s string machine), Scan (wavetables), Kink (phase distortion), Compass (vector synthesis), Hammer (acoustic piano), Snap (clavinet), Quill (harpsichord), Vibe (vibraphone and glockenspiel), Breath (blown flute, clarinet and pan pipe), Bow (bowed strings, violin to double bass), Fold (west-coast: a complex oscillator, a wavefolder and a low-pass gate), Rip (hard-sync leads and basses), Grain (granular clouds from built-in sounds), Pixel (an 8-bit sound chip), Lexi (a talking chip that speaks words at the pitch you play), Ether (theremin and ondes leads with a swooping hand and resonant speakers), Jawari (a sitar with a buzzing bridge and sympathetic strings tuned to a raga), Bellows (free reeds: accordion, harmonica and harmonium), Undertow (pitched surf: every note a breaking wave), Fern (fractal waveforms, a shape made of smaller copies of itself), Ratchet (pitch becomes rhythm: every note ticks at its own rate, so chords become polyrhythms), Bounce (balls dropped on a tuned surface, bouncing faster and softer until they settle), Life (a cellular automaton playing the partials, drawing its pattern on the spectrogram), Mesh (a small vibrating sheet, struck or rubbed: from drumhead to sheet metal), Sympathy (resonator notes that ring each other: chords bloom on shared harmonics, clashes buzz), Squall (pitched weather: rain, wind and thunder in the key you play), Rust (one cycle on a tape loop that wears out as you hold), Huddle (oscillators that pull each other into one tone), Shard (a pitched glitch: an oscillator cut into cycle-sized shards and replayed out of order), Drip (water drops and bubbles tuned to the note, from a single drip to a babbling brook), Haze (harmonics made of filtered noise, from pure tone to breath to wind), Spiral (partials placed by number series: primes, Fibonacci, the golden ratio, square roots), Helix (tones that spin around your head: binaural beats that stay alive in mono), Bloom (a plucked string in front of a loud amp: held notes bloom into feedback on a harmonic), Just (adaptive just intonation: held chords glide into pure ratios and stop beating), Cicada (insect song: clicking tymbals or a scraping file through a resonant body, in a chorus of callers), Corona (a drone machine: five drifting oscillators a note, a clocked chaos box or a melodic pair, through a rough, buzzing filter), Ivory (a physically modelled acoustic piano: felt hammers on real strings, a soundboard, dampers, a continuous pedal and strings that ring together), Walnut (a three-oscillator 1970s monosynth made polyphonic, with a driven ladder filter and drifting circuits) and Sine, modulation, effects and 277 factory presets. More instruments are added one spec at a time (see [Roadmap](#roadmap)). Read the manual, as a [PDF](docs/Synthmorph-Manual.pdf) or [on GitHub](docs/MANUAL.md) (every engine, its knobs and every factory preset) and the [changelog](CHANGELOG.md).

![Synthmorph](docs/media/screenshot.png)

## Listen

Every sample is a MIDI phrase played through the real engine with a factory preset (`render_demos`). Click a picture to listen. More in the [gallery](docs/SAMPLES.md).

| Preset | Phrase | |
|---|---|---|
| **Init** | chords | [<img src="docs/media/init-chords.png" width="420">](docs/media/init-chords.mp3) |
| **Soft Organ** | chords | [<img src="docs/media/organ-chords.png" width="420">](docs/media/organ-chords.mp3) |
| **Sine Pluck** | arp | [<img src="docs/media/pluck-arp.png" width="420">](docs/media/pluck-arp.mp3) |
| **Wide Layer** | lead | [<img src="docs/media/layer-lead.png" width="420">](docs/media/layer-lead.mp3) |
| **Glide Lead** | lead | [<img src="docs/media/glide-lead.png" width="420">](docs/media/glide-lead.mp3) |
| **Split Bass + Keys** | split | [<img src="docs/media/split-bass-keys.png" width="420">](docs/media/split-bass-keys.mp3) |
| **Wobble Bass** | bass | [<img src="docs/media/wobble-bass.png" width="420">](docs/media/wobble-bass.mp3) |
| **Analog Bass** | bass | [<img src="docs/media/analog-bass.png" width="420">](docs/media/analog-bass.mp3) |
| **Saw Lead** | lead | [<img src="docs/media/saw-lead.png" width="420">](docs/media/saw-lead.mp3) |
| **Warm Pad** | chords | [<img src="docs/media/warm-pad.png" width="420">](docs/media/warm-pad.mp3) |
| **Synth Brass** | chords | [<img src="docs/media/synth-brass.png" width="420">](docs/media/synth-brass.mp3) |
| **Square Pluck** | arp | [<img src="docs/media/square-pluck.png" width="420">](docs/media/square-pluck.mp3) |
| **Echo Pluck** | arp | [<img src="docs/media/echo-pluck.png" width="420">](docs/media/echo-pluck.mp3) |
| **Space Pad** | chords | [<img src="docs/media/space-pad.png" width="420">](docs/media/space-pad.mp3) |
| **PWM Strings** | chords | [<img src="docs/media/pwm-strings.png" width="420">](docs/media/pwm-strings.mp3) |
| **Night Wind** | drone | [<img src="docs/media/night-wind.png" width="420">](docs/media/night-wind.mp3) |
| **Laser Zap** | steps | [<img src="docs/media/laser-zap.png" width="420">](docs/media/laser-zap.mp3) |
| **Chord Stab** | comp | [<img src="docs/media/chord-stab.png" width="420">](docs/media/chord-stab.mp3) |
| **Noise Snap** | beat | [<img src="docs/media/noise-snap.png" width="420">](docs/media/noise-snap.mp3) |
| **Chorus Keys** | chords | [<img src="docs/media/chorus-keys.png" width="420">](docs/media/chorus-keys.mp3) |
| **Sub Drop** | hits | [<img src="docs/media/sub-drop.png" width="420">](docs/media/sub-drop.mp3) |
| **Sine Whistle** | lead | [<img src="docs/media/sine-whistle.png" width="420">](docs/media/sine-whistle.mp3) |
| **Tremolo Keys** | pedal | [<img src="docs/media/tremolo-keys.png" width="420">](docs/media/tremolo-keys.mp3) |
| **Tin Lullaby** | nocturne | [<img src="docs/media/tin-lullaby.png" width="420">](docs/media/tin-lullaby.mp3) |
| **Robot Chatter** | drone | [<img src="docs/media/robot-chatter.png" width="420">](docs/media/robot-chatter.mp3) |
| **Glass EP** (Opal) | dynamics | [<img src="docs/media/glass-ep.png" width="420">](docs/media/glass-ep.mp3) |
| **Tubular Bell** (Opal) | lead | [<img src="docs/media/tubular-bell.png" width="420">](docs/media/tubular-bell.mp3) |
| **FM Slap Bass** (Opal) | bass | [<img src="docs/media/fm-slap-bass.png" width="420">](docs/media/fm-slap-bass.mp3) |
| **Marimba** (Opal) | arp | [<img src="docs/media/marimba.png" width="420">](docs/media/marimba.mp3) |
| **Crystal Pad** (Opal) | chords | [<img src="docs/media/crystal-pad.png" width="420">](docs/media/crystal-pad.mp3) |
| **Metal Clang** (Opal) | arp | [<img src="docs/media/metal-clang.png" width="420">](docs/media/metal-clang.mp3) |
| **Opal Horns** (Opal) | chords | [<img src="docs/media/opal-horns.png" width="420">](docs/media/opal-horns.mp3) |
| **Teak Block** (Opal) | steps | [<img src="docs/media/teak-block.png" width="420">](docs/media/teak-block.mp3) |
| **Feedback Lead** (Opal) | lead | [<img src="docs/media/feedback-lead.png" width="420">](docs/media/feedback-lead.mp3) |
| **Opal Celesta** (Opal) | cadence | [<img src="docs/media/opal-celesta.png" width="420">](docs/media/opal-celesta.mp3) |
| **Dial Static** (Opal) | drone | [<img src="docs/media/dial-static.png" width="420">](docs/media/dial-static.mp3) |
| **Nylon** (Strand) | arp | [<img src="docs/media/nylon.png" width="420">](docs/media/nylon.mp3) |
| **Steel Pick** (Strand) | chords | [<img src="docs/media/steel-pick.png" width="420">](docs/media/steel-pick.mp3) |
| **Harp** (Strand) | arp | [<img src="docs/media/harp.png" width="420">](docs/media/harp.mp3) |
| **Koto** (Strand) | lead | [<img src="docs/media/koto.png" width="420">](docs/media/koto.mp3) |
| **Muted Bass** (Strand) | bass | [<img src="docs/media/muted-bass.png" width="420">](docs/media/muted-bass.mp3) |
| **Kalimba** (Strand) | arp | [<img src="docs/media/kalimba.png" width="420">](docs/media/kalimba.mp3) |
| **Twelve String** (Strand) | pedal | [<img src="docs/media/twelve-string.png" width="420">](docs/media/twelve-string.mp3) |
| **Pizz Strings** (Strand) | waltz | [<img src="docs/media/pizz-strings.png" width="420">](docs/media/pizz-strings.mp3) |
| **Gut Bass** (Strand) | funk | [<img src="docs/media/gut-bass.png" width="420">](docs/media/gut-bass.mp3) |
| **Bright Dulcimer** (Strand) | arp | [<img src="docs/media/bright-dulcimer.png" width="420">](docs/media/bright-dulcimer.mp3) |
| **Morning Dew** (Strand) | steps | [<img src="docs/media/morning-dew.png" width="420">](docs/media/morning-dew.mp3) |
| **Hollow Reed** (Prism) | lead | [<img src="docs/media/hollow-reed.png" width="420">](docs/media/hollow-reed.mp3) |
| **Glass Bells** (Prism) | arp | [<img src="docs/media/glass-bells.png" width="420">](docs/media/glass-bells.mp3) |
| **Comb Sweep** (Prism) | chords | [<img src="docs/media/comb-sweep.png" width="420">](docs/media/comb-sweep.mp3) |
| **Shimmer Pad** (Prism) | chords | [<img src="docs/media/shimmer-pad.png" width="420">](docs/media/shimmer-pad.mp3) |
| **Spectral Pluck** (Prism) | arp | [<img src="docs/media/spectral-pluck.png" width="420">](docs/media/spectral-pluck.mp3) |
| **Even Pipes** (Prism) | chords | [<img src="docs/media/even-pipes.png" width="420">](docs/media/even-pipes.mp3) |
| **Bronze Gong** (Prism) | hits | [<img src="docs/media/bronze-gong.png" width="420">](docs/media/bronze-gong.mp3) |
| **Formant Wah** (Prism) | riff | [<img src="docs/media/formant-wah.png" width="420">](docs/media/formant-wah.mp3) |
| **Buzzsaw Bass** (Prism) | bass | [<img src="docs/media/buzzsaw-bass.png" width="420">](docs/media/buzzsaw-bass.mp3) |
| **Partial Drift** (Prism) | drone | [<img src="docs/media/partial-drift.png" width="420">](docs/media/partial-drift.mp3) |
| **Spell Synthmorph** (Glyph) | spell | [<img src="docs/media/spell-synthmorph.png" width="420">](docs/media/spell-synthmorph.mp3) |
| **Heartbeat** (Glyph) | lead | [<img src="docs/media/heartbeat.png" width="420">](docs/media/heartbeat.mp3) |
| **Star Arp** (Glyph) | arp | [<img src="docs/media/star-arp.png" width="420">](docs/media/star-arp.mp3) |
| **Pixel Rain** (Glyph) | chords | [<img src="docs/media/pixel-rain.png" width="420">](docs/media/pixel-rain.mp3) |
| **Love Letter** (Glyph) | spell | [<img src="docs/media/love-letter.png" width="420">](docs/media/love-letter.mp3) |
| **Moon Rise** (Glyph) | drone | [<img src="docs/media/moon-rise.png" width="420">](docs/media/moon-rise.mp3) |
| **Digit Keys** (Glyph) | count | [<img src="docs/media/digit-keys.png" width="420">](docs/media/digit-keys.mp3) |
| **Spiral Loop** (Glyph) | chords | [<img src="docs/media/spiral-loop.png" width="420">](docs/media/spiral-loop.mp3) |
| **Drawn Bass** (Glyph) | bass | [<img src="docs/media/drawn-bass.png" width="420">](docs/media/drawn-bass.mp3) |
| **Full Organ** (Drawbar) | chords | [<img src="docs/media/full-organ.png" width="420">](docs/media/full-organ.mp3) |
| **Jazz Perc** (Drawbar) | comp | [<img src="docs/media/jazz-perc.png" width="420">](docs/media/jazz-perc.mp3) |
| **Rock Organ** (Drawbar) | chords | [<img src="docs/media/rock-organ.png" width="420">](docs/media/rock-organ.mp3) |
| **Flute** (Drawbar) | lead | [<img src="docs/media/flute.png" width="420">](docs/media/flute.mp3) |
| **Gospel Bass** (Drawbar) | bass | [<img src="docs/media/gospel-bass.png" width="420">](docs/media/gospel-bass.mp3) |
| **Chapel Stops** (Drawbar) | chords | [<img src="docs/media/chapel-stops.png" width="420">](docs/media/chapel-stops.mp3) |
| **Ballad Perc** (Drawbar) | cadence | [<img src="docs/media/ballad-perc.png" width="420">](docs/media/ballad-perc.mp3) |
| **Bubble Organ** (Drawbar) | funk | [<img src="docs/media/bubble-organ.png" width="420">](docs/media/bubble-organ.mp3) |
| **Pipe Whistle** (Drawbar) | riff | [<img src="docs/media/pipe-whistle.png" width="420">](docs/media/pipe-whistle.mp3) |
| **Growl Swell** (Drawbar) | swell | [<img src="docs/media/growl-swell.png" width="420">](docs/media/growl-swell.mp3) |
| **Acid Line** (Squelch) | acid | [<img src="docs/media/acid-line.png" width="420">](docs/media/acid-line.mp3) |
| **Square Acid** (Squelch) | acid | [<img src="docs/media/square-acid.png" width="420">](docs/media/square-acid.mp3) |
| **Rubber Bass** (Squelch) | bass | [<img src="docs/media/rubber-bass.png" width="420">](docs/media/rubber-bass.mp3) |
| **Acid Scream** (Squelch) | acid | [<img src="docs/media/acid-scream.png" width="420">](docs/media/acid-scream.mp3) |
| **Filter Tide** (Squelch) | drone | [<img src="docs/media/filter-tide.png" width="420">](docs/media/filter-tide.mp3) |
| **Sub Square** (Squelch) | hits | [<img src="docs/media/sub-square.png" width="420">](docs/media/sub-square.mp3) |
| **Acid Rain** (Squelch) | arp | [<img src="docs/media/acid-rain.png" width="420">](docs/media/acid-rain.mp3) |
| **Chirp Lead** (Squelch) | lead | [<img src="docs/media/chirp-lead.png" width="420">](docs/media/chirp-lead.mp3) |
| **Zap Kit** (Squelch) | beat | [<img src="docs/media/zap-kit.png" width="420">](docs/media/zap-kit.mp3) |
| **Aah Choir** (Chorale) | chords | [<img src="docs/media/aah-choir.png" width="420">](docs/media/aah-choir.mp3) |
| **Ooh Pad** (Chorale) | chords | [<img src="docs/media/ooh-pad.png" width="420">](docs/media/ooh-pad.mp3) |
| **Talking Bass** (Chorale) | bass | [<img src="docs/media/talking-bass.png" width="420">](docs/media/talking-bass.mp3) |
| **Soprano Lead** (Chorale) | lead | [<img src="docs/media/soprano-lead.png" width="420">](docs/media/soprano-lead.mp3) |
| **Robot Speech** (Chorale) | arp | [<img src="docs/media/robot-speech.png" width="420">](docs/media/robot-speech.mp3) |
| **Monk Drone** (Chorale) | drone | [<img src="docs/media/monk-drone.png" width="420">](docs/media/monk-drone.mp3) |
| **Small Voices** (Chorale) | cadence | [<img src="docs/media/small-voices.png" width="420">](docs/media/small-voices.mp3) |
| **Hum Pluck** (Chorale) | arp | [<img src="docs/media/hum-pluck.png" width="420">](docs/media/hum-pluck.mp3) |
| **Whisper Pad** (Chorale) | chords | [<img src="docs/media/whisper-pad.png" width="420">](docs/media/whisper-pad.mp3) |
| **Wah Voice** (Chorale) | riff | [<img src="docs/media/wah-voice.png" width="420">](docs/media/wah-voice.mp3) |
| **Suitcase** (Tine) | chords | [<img src="docs/media/suitcase.png" width="420">](docs/media/suitcase.mp3) |
| **Bell Keys** (Tine) | dynamics | [<img src="docs/media/bell-keys.png" width="420">](docs/media/bell-keys.mp3) |
| **Barking Tines** (Tine) | dynamics | [<img src="docs/media/barking-tines.png" width="420">](docs/media/barking-tines.mp3) |
| **Reed Piano** (Tine) | chords | [<img src="docs/media/reed-piano.png" width="420">](docs/media/reed-piano.mp3) |
| **Soft Reed** (Tine) | arp | [<img src="docs/media/soft-reed.png" width="420">](docs/media/soft-reed.mp3) |
| **Tine Bass** (Tine) | bass | [<img src="docs/media/tine-bass.png" width="420">](docs/media/tine-bass.mp3) |
| **Music Box** (Tine) | arp | [<img src="docs/media/music-box.png" width="420">](docs/media/music-box.mp3) |
| **Wah Reed** (Tine) | funk | [<img src="docs/media/wah-reed.png" width="420">](docs/media/wah-reed.mp3) |
| **Dream Tines** (Tine) | pedal | [<img src="docs/media/dream-tines.png" width="420">](docs/media/dream-tines.mp3) |
| **Round Keys** (Tine) | comp | [<img src="docs/media/round-keys.png" width="420">](docs/media/round-keys.mp3) |
| **Boom Kit** (Kit) | beat | [<img src="docs/media/boom-kit.png" width="420">](docs/media/boom-kit.mp3) |
| **House Kit** (Kit) | beat | [<img src="docs/media/house-kit.png" width="420">](docs/media/house-kit.mp3) |
| **Electro Kit** (Kit) | beat | [<img src="docs/media/electro-kit.png" width="420">](docs/media/electro-kit.mp3) |
| **Sub Kick** (Kit) | beat | [<img src="docs/media/sub-kick.png" width="420">](docs/media/sub-kick.mp3) |
| **Dusty Kit** (Kit) | beat | [<img src="docs/media/dusty-kit.png" width="420">](docs/media/dusty-kit.mp3) |
| **Dry Kit** (Kit) | beat | [<img src="docs/media/dry-kit.png" width="420">](docs/media/dry-kit.mp3) |
| **Hall Kit** (Kit) | beat | [<img src="docs/media/hall-kit.png" width="420">](docs/media/hall-kit.mp3) |
| **Clank Kit** (Kit) | beat | [<img src="docs/media/clank-kit.png" width="420">](docs/media/clank-kit.mp3) |
| **Timbale Kit** (Kit) | beat | [<img src="docs/media/timbale-kit.png" width="420">](docs/media/timbale-kit.mp3) |
| **Wood Marimba** (Hollow) | arp | [<img src="docs/media/wood-marimba.png" width="420">](docs/media/wood-marimba.mp3) |
| **Glass Bowl** (Hollow) | chords | [<img src="docs/media/glass-bowl.png" width="420">](docs/media/glass-bowl.mp3) |
| **Bowed Metal** (Hollow) | drone | [<img src="docs/media/bowed-metal.png" width="420">](docs/media/bowed-metal.mp3) |
| **Steel Flute** (Hollow) | lead | [<img src="docs/media/steel-flute.png" width="420">](docs/media/steel-flute.mp3) |
| **Gong Hit** (Hollow) | hits | [<img src="docs/media/gong-hit.png" width="420">](docs/media/gong-hit.mp3) |
| **Thumb Piano** (Hollow) | arp | [<img src="docs/media/thumb-piano.png" width="420">](docs/media/thumb-piano.mp3) |
| **Singing Glass** (Hollow) | chords | [<img src="docs/media/singing-glass.png" width="420">](docs/media/singing-glass.mp3) |
| **Wood Pipe** (Hollow) | breaths | [<img src="docs/media/wood-pipe.png" width="420">](docs/media/wood-pipe.mp3) |
| **Tower Bells** (Hollow) | hits | [<img src="docs/media/tower-bells.png" width="420">](docs/media/tower-bells.mp3) |
| **Log Drum** (Hollow) | bass | [<img src="docs/media/log-drum.png" width="420">](docs/media/log-drum.mp3) |
| **Murmuration** (Swarm) | chords | [<img src="docs/media/murmuration.png" width="420">](docs/media/murmuration.mp3) |
| **Hive Lead** (Swarm) | lead | [<img src="docs/media/hive-lead.png" width="420">](docs/media/hive-lead.mp3) |
| **Calm Choir** (Swarm) | chords | [<img src="docs/media/calm-choir.png" width="420">](docs/media/calm-choir.mp3) |
| **Starling Drone** (Swarm) | drone | [<img src="docs/media/starling-drone.png" width="420">](docs/media/starling-drone.mp3) |
| **Dispersal Pad** (Swarm) | chords | [<img src="docs/media/dispersal-pad.png" width="420">](docs/media/dispersal-pad.mp3) |
| **Flock Bass** (Swarm) | bass | [<img src="docs/media/flock-bass.png" width="420">](docs/media/flock-bass.mp3) |
| **Homing Pluck** (Swarm) | arp | [<img src="docs/media/homing-pluck.png" width="420">](docs/media/homing-pluck.mp3) |
| **Dawn Chorus** (Swarm) | count | [<img src="docs/media/dawn-chorus.png" width="420">](docs/media/dawn-chorus.mp3) |
| **Flutter Strings** (Swarm) | cadence | [<img src="docs/media/flutter-strings.png" width="420">](docs/media/flutter-strings.mp3) |
| **Locust Rise** (Swarm) | drone | [<img src="docs/media/locust-rise.png" width="420">](docs/media/locust-rise.mp3) |
| **Strange Bass** (Orbit) | bass | [<img src="docs/media/strange-bass.png" width="420">](docs/media/strange-bass.mp3) |
| **Butterfly Lead** (Orbit) | lead | [<img src="docs/media/butterfly-lead.png" width="420">](docs/media/butterfly-lead.mp3) |
| **Circuit Drone** (Orbit) | drone | [<img src="docs/media/circuit-drone.png" width="420">](docs/media/circuit-drone.mp3) |
| **Period Doubling** (Orbit) | chords | [<img src="docs/media/period-doubling.png" width="420">](docs/media/period-doubling.mp3) |
| **Spark Pluck** (Orbit) | arp | [<img src="docs/media/spark-pluck.png" width="420">](docs/media/spark-pluck.mp3) |
| **Scroll Bass** (Orbit) | acid | [<img src="docs/media/scroll-bass.png" width="420">](docs/media/scroll-bass.mp3) |
| **Storm Pad** (Orbit) | chords | [<img src="docs/media/storm-pad.png" width="420">](docs/media/storm-pad.mp3) |
| **Static Hits** (Orbit) | steps | [<img src="docs/media/static-hits.png" width="420">](docs/media/static-hits.mp3) |
| **Tame Keys** (Orbit) | dynamics | [<img src="docs/media/tame-keys.png" width="420">](docs/media/tame-keys.mp3) |
| **Velvet Ensemble** (Velvet) | chords | [<img src="docs/media/velvet-ensemble.png" width="420">](docs/media/velvet-ensemble.mp3) |
| **Slow Swell** (Velvet) | drone | [<img src="docs/media/slow-swell.png" width="420">](docs/media/slow-swell.mp3) |
| **Bright Section** (Velvet) | chords | [<img src="docs/media/bright-section.png" width="420">](docs/media/bright-section.mp3) |
| **Cello Bass** (Velvet) | bass | [<img src="docs/media/cello-bass.png" width="420">](docs/media/cello-bass.mp3) |
| **Solo Viola** (Velvet) | lead | [<img src="docs/media/solo-viola.png" width="420">](docs/media/solo-viola.mp3) |
| **Shimmer Strings** (Velvet) | chords | [<img src="docs/media/shimmer-strings.png" width="420">](docs/media/shimmer-strings.mp3) |
| **String Stabs** (Velvet) | funk | [<img src="docs/media/string-stabs.png" width="420">](docs/media/string-stabs.mp3) |
| **Static Strings** (Velvet) | comp | [<img src="docs/media/static-strings.png" width="420">](docs/media/static-strings.mp3) |
| **Pizzicato** (Velvet) | arp | [<img src="docs/media/pizzicato.png" width="420">](docs/media/pizzicato.mp3) |
| **Tidal Strings** (Velvet) | drone | [<img src="docs/media/tidal-strings.png" width="420">](docs/media/tidal-strings.mp3) |
| **Scan Pad** (Scan) | chords | [<img src="docs/media/scan-pad.png" width="420">](docs/media/scan-pad.mp3) |
| **Vowel Bass** (Scan) | bass | [<img src="docs/media/vowel-bass.png" width="420">](docs/media/vowel-bass.mp3) |
| **Digital Bells** (Scan) | arp | [<img src="docs/media/digital-bells.png" width="420">](docs/media/digital-bells.mp3) |
| **Sync Lead** (Scan) | lead | [<img src="docs/media/sync-lead.png" width="420">](docs/media/sync-lead.mp3) |
| **Fold Sweep** (Scan) | drone | [<img src="docs/media/fold-sweep.png" width="420">](docs/media/fold-sweep.mp3) |
| **Fold Growl** (Scan) | bass | [<img src="docs/media/fold-growl.png" width="420">](docs/media/fold-growl.mp3) |
| **Stepped Pulse** (Scan) | arp | [<img src="docs/media/stepped-pulse.png" width="420">](docs/media/stepped-pulse.mp3) |
| **Vowel Mist** (Scan) | cadence | [<img src="docs/media/vowel-mist.png" width="420">](docs/media/vowel-mist.mp3) |
| **Table Organ** (Scan) | comp | [<img src="docs/media/table-organ.png" width="420">](docs/media/table-organ.mp3) |
| **Sync Brass** (Scan) | dynamics | [<img src="docs/media/sync-brass.png" width="420">](docs/media/sync-brass.mp3) |
| **Kink Bass** (Kink) | bass | [<img src="docs/media/kink-bass.png" width="420">](docs/media/kink-bass.mp3) |
| **Phase Brass** (Kink) | chords | [<img src="docs/media/phase-brass.png" width="420">](docs/media/phase-brass.mp3) |
| **Reso Sweep** (Kink) | chords | [<img src="docs/media/reso-sweep.png" width="420">](docs/media/reso-sweep.mp3) |
| **Alternate Keys** (Kink) | arp | [<img src="docs/media/alternate-keys.png" width="420">](docs/media/alternate-keys.mp3) |
| **Ring Bell** (Kink) | lead | [<img src="docs/media/ring-bell.png" width="420">](docs/media/ring-bell.mp3) |
| **Bent Lead** (Kink) | lead | [<img src="docs/media/bent-lead.png" width="420">](docs/media/bent-lead.mp3) |
| **Reso Pluck** (Kink) | arp | [<img src="docs/media/reso-pluck.png" width="420">](docs/media/reso-pluck.mp3) |
| **Phase Strings** (Kink) | chords | [<img src="docs/media/phase-strings.png" width="420">](docs/media/phase-strings.mp3) |
| **Phase Organ** (Kink) | comp | [<img src="docs/media/phase-organ.png" width="420">](docs/media/phase-organ.mp3) |
| **Ring Drone** (Kink) | drone | [<img src="docs/media/ring-drone.png" width="420">](docs/media/ring-drone.mp3) |
| **Compass Pad** (Compass) | drone | [<img src="docs/media/compass-pad.png" width="420">](docs/media/compass-pad.mp3) |
| **Vowel Drift** (Compass) | chords | [<img src="docs/media/vowel-drift.png" width="420">](docs/media/vowel-drift.mp3) |
| **Sweep Bass** (Compass) | bass | [<img src="docs/media/sweep-bass.png" width="420">](docs/media/sweep-bass.mp3) |
| **Spinning Glass** (Compass) | arp | [<img src="docs/media/spinning-glass.png" width="420">](docs/media/spinning-glass.mp3) |
| **Wander Keys** (Compass) | lead | [<img src="docs/media/wander-keys.png" width="420">](docs/media/wander-keys.mp3) |
| **Compass Lead** (Compass) | lead | [<img src="docs/media/compass-lead.png" width="420">](docs/media/compass-lead.mp3) |
| **Dust Storm** (Compass) | drone | [<img src="docs/media/dust-storm.png" width="420">](docs/media/dust-storm.mp3) |
| **Diamond Bass** (Compass) | acid | [<img src="docs/media/diamond-bass.png" width="420">](docs/media/diamond-bass.mp3) |
| **Tilt Organ** (Compass) | comp | [<img src="docs/media/tilt-organ.png" width="420">](docs/media/tilt-organ.mp3) |
| **Compass Brass** (Compass) | chords | [<img src="docs/media/compass-brass.png" width="420">](docs/media/compass-brass.mp3) |
| **Concert Grand** (Hammer) | dynamics | [<img src="docs/media/concert-grand.png" width="420">](docs/media/concert-grand.mp3) |
| **Bright Grand** (Hammer) | chords | [<img src="docs/media/bright-grand.png" width="420">](docs/media/bright-grand.mp3) |
| **Upright** (Hammer) | pedal | [<img src="docs/media/upright.png" width="420">](docs/media/upright.mp3) |
| **Felt Piano** (Hammer) | pedal | [<img src="docs/media/felt-piano.png" width="420">](docs/media/felt-piano.mp3) |
| **Honky Keys** (Hammer) | split | [<img src="docs/media/honky-keys.png" width="420">](docs/media/honky-keys.mp3) |
| **Mist Piano** (Hammer) | nocturne | [<img src="docs/media/mist-piano.png" width="420">](docs/media/mist-piano.mp3) |
| **Tack Piano** (Hammer) | comp | [<img src="docs/media/tack-piano.png" width="420">](docs/media/tack-piano.mp3) |
| **Wire Bells** (Hammer) | arp | [<img src="docs/media/wire-bells.png" width="420">](docs/media/wire-bells.mp3) |
| **Rising Keys** (Hammer) | chords | [<img src="docs/media/rising-keys.png" width="420">](docs/media/rising-keys.mp3) |
| **Grand Bass** (Hammer) | bass | [<img src="docs/media/grand-bass.png" width="420">](docs/media/grand-bass.mp3) |
| **Funk Clav** (Snap) | funk | [<img src="docs/media/funk-clav.png" width="420">](docs/media/funk-clav.mp3) |
| **Auto Wah Clav** (Snap) | funk | [<img src="docs/media/auto-wah-clav.png" width="420">](docs/media/auto-wah-clav.mp3) |
| **Muted Snap** (Snap) | arp | [<img src="docs/media/muted-snap.png" width="420">](docs/media/muted-snap.mp3) |
| **Clav Bass** (Snap) | bass | [<img src="docs/media/clav-bass.png" width="420">](docs/media/clav-bass.mp3) |
| **Thin Clav** (Snap) | chords | [<img src="docs/media/thin-clav.png" width="420">](docs/media/thin-clav.mp3) |
| **Wah Lead** (Snap) | lead | [<img src="docs/media/wah-lead.png" width="420">](docs/media/wah-lead.mp3) |
| **Fuzz Snap** (Snap) | riff | [<img src="docs/media/fuzz-snap.png" width="420">](docs/media/fuzz-snap.mp3) |
| **Open Ring** (Snap) | pedal | [<img src="docs/media/open-ring.png" width="420">](docs/media/open-ring.mp3) |
| **Felt Tap** (Snap) | steps | [<img src="docs/media/felt-tap.png" width="420">](docs/media/felt-tap.mp3) |
| **Step Wah** (Snap) | funk | [<img src="docs/media/step-wah.png" width="420">](docs/media/step-wah.mp3) |
| **Concert Harpsichord** (Quill) | arp | [<img src="docs/media/concert-harpsichord.png" width="420">](docs/media/concert-harpsichord.mp3) |
| **Single Eight** (Quill) | chords | [<img src="docs/media/single-eight.png" width="420">](docs/media/single-eight.mp3) |
| **Lute Stop** (Quill) | lead | [<img src="docs/media/lute-stop.png" width="420">](docs/media/lute-stop.mp3) |
| **Buff Pizzicato** (Quill) | bass | [<img src="docs/media/buff-pizzicato.png" width="420">](docs/media/buff-pizzicato.mp3) |
| **Sixties Pop** (Quill) | chords | [<img src="docs/media/sixties-pop.png" width="420">](docs/media/sixties-pop.mp3) |
| **Little Spinet** (Quill) | lead | [<img src="docs/media/little-spinet.png" width="420">](docs/media/little-spinet.mp3) |
| **Wide Shimmer** (Quill) | cadence | [<img src="docs/media/wide-shimmer.png" width="420">](docs/media/wide-shimmer.mp3) |
| **Continuo Bass** (Quill) | bass | [<img src="docs/media/continuo-bass.png" width="420">](docs/media/continuo-bass.mp3) |
| **Quill Scratch** (Quill) | funk | [<img src="docs/media/quill-scratch.png" width="420">](docs/media/quill-scratch.mp3) |
| **Soft Leather** (Quill) | dynamics | [<img src="docs/media/soft-leather.png" width="420">](docs/media/soft-leather.mp3) |
| **Ballad Vibes** (Vibe) | chords | [<img src="docs/media/ballad-vibes.png" width="420">](docs/media/ballad-vibes.mp3) |
| **Dry Vibes** (Vibe) | lead | [<img src="docs/media/dry-vibes.png" width="420">](docs/media/dry-vibes.mp3) |
| **Slow Motor** (Vibe) | chords | [<img src="docs/media/slow-motor.png" width="420">](docs/media/slow-motor.mp3) |
| **Glockenspiel** (Vibe) | arp | [<img src="docs/media/glockenspiel.png" width="420">](docs/media/glockenspiel.mp3) |
| **Celesta Box** (Vibe) | arp | [<img src="docs/media/celesta-box.png" width="420">](docs/media/celesta-box.mp3) |
| **Halo Bars** (Vibe) | chords | [<img src="docs/media/halo-bars.png" width="420">](docs/media/halo-bars.mp3) |
| **Hollow Bars** (Vibe) | riff | [<img src="docs/media/hollow-bars.png" width="420">](docs/media/hollow-bars.mp3) |
| **Fast Tremolo** (Vibe) | comp | [<img src="docs/media/fast-tremolo.png" width="420">](docs/media/fast-tremolo.mp3) |
| **Low Bars** (Vibe) | bass | [<img src="docs/media/low-bars.png" width="420">](docs/media/low-bars.mp3) |
| **Ice Drops** (Vibe) | steps | [<img src="docs/media/ice-drops.png" width="420">](docs/media/ice-drops.mp3) |
| **Concert Flute** (Breath) | lead | [<img src="docs/media/concert-flute.png" width="420">](docs/media/concert-flute.mp3) |
| **Low Clarinet** (Breath) | lead | [<img src="docs/media/low-clarinet.png" width="420">](docs/media/low-clarinet.mp3) |
| **Pan Pipes** (Breath) | breaths | [<img src="docs/media/pan-pipes.png" width="420">](docs/media/pan-pipes.mp3) |
| **Shakuhachi Air** (Breath) | breaths | [<img src="docs/media/shakuhachi-air.png" width="420">](docs/media/shakuhachi-air.mp3) |
| **Breath Pad** (Breath) | chords | [<img src="docs/media/breath-pad.png" width="420">](docs/media/breath-pad.mp3) |
| **Jazz Flute** (Breath) | riff | [<img src="docs/media/jazz-flute.png" width="420">](docs/media/jazz-flute.mp3) |
| **Clarinet Choir** (Breath) | cadence | [<img src="docs/media/clarinet-choir.png" width="420">](docs/media/clarinet-choir.mp3) |
| **Woody Bass** (Breath) | bass | [<img src="docs/media/woody-bass.png" width="420">](docs/media/woody-bass.mp3) |
| **Chiff Pipes** (Breath) | count | [<img src="docs/media/chiff-pipes.png" width="420">](docs/media/chiff-pipes.mp3) |
| **Bottle Blow** (Breath) | drone | [<img src="docs/media/bottle-blow.png" width="420">](docs/media/bottle-blow.mp3) |
| **Solo Violin** (Bow) | lead | [<img src="docs/media/solo-violin.png" width="420">](docs/media/solo-violin.mp3) |
| **Cello** (Bow) | bowing | [<img src="docs/media/cello.png" width="420">](docs/media/cello.mp3) |
| **Pizz Bass** (Bow) | bass | [<img src="docs/media/pizz-bass.png" width="420">](docs/media/pizz-bass.mp3) |
| **Ponticello** (Bow) | lead | [<img src="docs/media/ponticello.png" width="420">](docs/media/ponticello.mp3) |
| **Muted Violin** (Bow) | lead | [<img src="docs/media/muted-violin.png" width="420">](docs/media/muted-violin.mp3) |
| **String Quartet** (Bow) | chords | [<img src="docs/media/string-quartet.png" width="420">](docs/media/string-quartet.mp3) |
| **Tremolo Bows** (Bow) | chords | [<img src="docs/media/tremolo-bows.png" width="420">](docs/media/tremolo-bows.mp3) |
| **Arco Bass** (Bow) | bass | [<img src="docs/media/arco-bass.png" width="420">](docs/media/arco-bass.mp3) |
| **Flautando** (Bow) | swell | [<img src="docs/media/flautando.png" width="420">](docs/media/flautando.mp3) |
| **Col Legno** (Bow) | arp | [<img src="docs/media/col-legno.png" width="420">](docs/media/col-legno.mp3) |
| **Grit Drone** (Bow) | drone | [<img src="docs/media/grit-drone.png" width="420">](docs/media/grit-drone.mp3) |
| **Bongo Ping** (Fold) | steps | [<img src="docs/media/bongo-ping.png" width="420">](docs/media/bongo-ping.mp3) |
| **Folded Bass** (Fold) | bass | [<img src="docs/media/folded-bass.png" width="420">](docs/media/folded-bass.mp3) |
| **Clang Bell** (Fold) | arp | [<img src="docs/media/clang-bell.png" width="420">](docs/media/clang-bell.mp3) |
| **Growl Lead** (Fold) | lead | [<img src="docs/media/growl-lead.png" width="420">](docs/media/growl-lead.mp3) |
| **Wood Drone** (Fold) | chords | [<img src="docs/media/wood-drone.png" width="420">](docs/media/wood-drone.mp3) |
| **Vactrol Pluck** (Fold) | arp | [<img src="docs/media/vactrol-pluck.png" width="420">](docs/media/vactrol-pluck.mp3) |
| **Folded Pad** (Fold) | cadence | [<img src="docs/media/folded-pad.png" width="420">](docs/media/folded-pad.mp3) |
| **Ping Bass** (Fold) | acid | [<img src="docs/media/ping-bass.png" width="420">](docs/media/ping-bass.mp3) |
| **Tin Drum** (Fold) | funk | [<img src="docs/media/tin-drum.png" width="420">](docs/media/tin-drum.mp3) |
| **Static Garden** (Fold) | drone | [<img src="docs/media/static-garden.png" width="420">](docs/media/static-garden.mp3) |
| **Hard Sync Lead** (Rip) | lead | [<img src="docs/media/hard-sync-lead.png" width="420">](docs/media/hard-sync-lead.mp3) |
| **Rip Bass** (Rip) | bass | [<img src="docs/media/rip-bass.png" width="420">](docs/media/rip-bass.mp3) |
| **Rising Sync** (Rip) | lead | [<img src="docs/media/rising-sync.png" width="420">](docs/media/rising-sync.mp3) |
| **Brass Stab** (Rip) | chords | [<img src="docs/media/brass-stab.png" width="420">](docs/media/brass-stab.mp3) |
| **Ring Mod Bell** (Rip) | arp | [<img src="docs/media/ring-mod-bell.png" width="420">](docs/media/ring-mod-bell.mp3) |
| **Slow Tear** (Rip) | chords | [<img src="docs/media/slow-tear.png" width="420">](docs/media/slow-tear.mp3) |
| **Zap Pluck** (Rip) | arp | [<img src="docs/media/zap-pluck.png" width="420">](docs/media/zap-pluck.mp3) |
| **Bite Keys** (Rip) | dynamics | [<img src="docs/media/bite-keys.png" width="420">](docs/media/bite-keys.mp3) |
| **Random Rip** (Rip) | drone | [<img src="docs/media/random-rip.png" width="420">](docs/media/random-rip.mp3) |
| **Torn Lead** (Rip) | riff | [<img src="docs/media/torn-lead.png" width="420">](docs/media/torn-lead.mp3) |
| **Glass Cloud** (Grain) | chords | [<img src="docs/media/glass-cloud.png" width="420">](docs/media/glass-cloud.mp3) |
| **Choir Drift** (Grain) | drone | [<img src="docs/media/choir-drift.png" width="420">](docs/media/choir-drift.mp3) |
| **Bell Dust** (Grain) | arp | [<img src="docs/media/bell-dust.png" width="420">](docs/media/bell-dust.mp3) |
| **Morph Pad** (Grain) | chords | [<img src="docs/media/morph-pad.png" width="420">](docs/media/morph-pad.mp3) |
| **Air Texture** (Grain) | drone | [<img src="docs/media/air-texture.png" width="420">](docs/media/air-texture.mp3) |
| **Formant Voice** (Grain) | lead | [<img src="docs/media/formant-voice.png" width="420">](docs/media/formant-voice.mp3) |
| **Grain Bass** (Grain) | bass | [<img src="docs/media/grain-bass.png" width="420">](docs/media/grain-bass.mp3) |
| **Dusty Organ** (Grain) | comp | [<img src="docs/media/dusty-organ.png" width="420">](docs/media/dusty-organ.mp3) |
| **Frozen Strings** (Grain) | chords | [<img src="docs/media/frozen-strings.png" width="420">](docs/media/frozen-strings.mp3) |
| **Tape Stutter** (Grain) | lead | [<img src="docs/media/tape-stutter.png" width="420">](docs/media/tape-stutter.mp3) |
| **Octave Halo** (Grain) | drone | [<img src="docs/media/octave-halo.png" width="420">](docs/media/octave-halo.mp3) |
| **Square Lead** (Pixel) | lead | [<img src="docs/media/square-lead.png" width="420">](docs/media/square-lead.mp3) |
| **Triangle Bass** (Pixel) | bass | [<img src="docs/media/triangle-bass.png" width="420">](docs/media/triangle-bass.mp3) |
| **Tracker Chord** (Pixel) | arp | [<img src="docs/media/tracker-chord.png" width="420">](docs/media/tracker-chord.mp3) |
| **Sync Sweep** (Pixel) | lead | [<img src="docs/media/sync-sweep.png" width="420">](docs/media/sync-sweep.mp3) |
| **Laser Coin** (Pixel) | arp | [<img src="docs/media/laser-coin.png" width="420">](docs/media/laser-coin.mp3) |
| **Noise Kit** (Pixel) | beat | [<img src="docs/media/noise-kit.png" width="420">](docs/media/noise-kit.mp3) |
| **Bit Bells** (Pixel) | cadence | [<img src="docs/media/bit-bells.png" width="420">](docs/media/bit-bells.mp3) |
| **Pulse Pad** (Pixel) | chords | [<img src="docs/media/pulse-pad.png" width="420">](docs/media/pulse-pad.mp3) |
| **Bit Bass** (Pixel) | acid | [<img src="docs/media/bit-bass.png" width="420">](docs/media/bit-bass.mp3) |
| **Zap Toms** (Pixel) | steps | [<img src="docs/media/zap-toms.png" width="420">](docs/media/zap-toms.mp3) |
| **Power Up** (Pixel) | count | [<img src="docs/media/power-up.png" width="420">](docs/media/power-up.mp3) |
| **Count In** (Lexi) | count | [<img src="docs/media/count-in.png" width="420">](docs/media/count-in.mp3) |
| **Robot Hello** (Lexi) | lead | [<img src="docs/media/robot-hello.png" width="420">](docs/media/robot-hello.mp3) |
| **Ooh Machine** (Lexi) | chords | [<img src="docs/media/ooh-machine.png" width="420">](docs/media/ooh-machine.mp3) |
| **Speak Keys** (Lexi) | arp | [<img src="docs/media/speak-keys.png" width="420">](docs/media/speak-keys.mp3) |
| **Morph Scrub** (Lexi) | drone | [<img src="docs/media/morph-scrub.png" width="420">](docs/media/morph-scrub.mp3) |
| **Big Voice** (Lexi) | bass | [<img src="docs/media/big-voice.png" width="420">](docs/media/big-voice.mp3) |
| **Yeah Lead** (Lexi) | lead | [<img src="docs/media/yeah-lead.png" width="420">](docs/media/yeah-lead.mp3) |
| **Hush Choir** (Lexi) | cadence | [<img src="docs/media/hush-choir.png" width="420">](docs/media/hush-choir.mp3) |
| **Beat Talk** (Lexi) | beat | [<img src="docs/media/beat-talk.png" width="420">](docs/media/beat-talk.mp3) |
| **Go Stop** (Lexi) | steps | [<img src="docs/media/go-stop.png" width="420">](docs/media/go-stop.mp3) |
| **Theremin** (Ether) | swoop | [<img src="docs/media/theremin.png" width="420">](docs/media/theremin.mp3) |
| **Space Signal** (Ether) | swoop | [<img src="docs/media/space-signal.png" width="420">](docs/media/space-signal.mp3) |
| **Ondes Palm** (Ether) | lead | [<img src="docs/media/ondes-palm.png" width="420">](docs/media/ondes-palm.mp3) |
| **Gong Ondes** (Ether) | lead | [<img src="docs/media/gong-ondes.png" width="420">](docs/media/gong-ondes.mp3) |
| **Nasal Ondes** (Ether) | lead | [<img src="docs/media/nasal-ondes.png" width="420">](docs/media/nasal-ondes.mp3) |
| **Hum Bass** (Ether) | bass | [<img src="docs/media/hum-bass.png" width="420">](docs/media/hum-bass.mp3) |
| **Ghost Pad** (Ether) | chords | [<img src="docs/media/ghost-pad.png" width="420">](docs/media/ghost-pad.mp3) |
| **Night Whistle** (Ether) | lead | [<img src="docs/media/night-whistle.png" width="420">](docs/media/night-whistle.mp3) |
| **Spring Pluck** (Ether) | arp | [<img src="docs/media/spring-pluck.png" width="420">](docs/media/spring-pluck.mp3) |
| **Singing Saw** (Ether) | breaths | [<img src="docs/media/singing-saw.png" width="420">](docs/media/singing-saw.mp3) |
| **Sitar** (Jawari) | meend | [<img src="docs/media/sitar.png" width="420">](docs/media/sitar.mp3) |
| **Bright Jawari** (Jawari) | lead | [<img src="docs/media/bright-jawari.png" width="420">](docs/media/bright-jawari.mp3) |
| **Taraf Drone** (Jawari) | drone | [<img src="docs/media/taraf-drone.png" width="420">](docs/media/taraf-drone.mp3) |
| **Raga Arp** (Jawari) | arp | [<img src="docs/media/raga-arp.png" width="420">](docs/media/raga-arp.mp3) |
| **Dark Surbahar** (Jawari) | bass | [<img src="docs/media/dark-surbahar.png" width="420">](docs/media/dark-surbahar.mp3) |
| **Bloom Strings** (Jawari) | chords | [<img src="docs/media/bloom-strings.png" width="420">](docs/media/bloom-strings.mp3) |
| **Dry Wire** (Jawari) | funk | [<img src="docs/media/dry-wire.png" width="420">](docs/media/dry-wire.mp3) |
| **Slide Sitar** (Jawari) | riff | [<img src="docs/media/slide-sitar.png" width="420">](docs/media/slide-sitar.mp3) |
| **Chikari Strum** (Jawari) | steps | [<img src="docs/media/chikari-strum.png" width="420">](docs/media/chikari-strum.mp3) |
| **Marwa Dusk** (Jawari) | rub | [<img src="docs/media/marwa-dusk.png" width="420">](docs/media/marwa-dusk.mp3) |
| **Paris Musette** (Bellows) | swell | [<img src="docs/media/paris-musette.png" width="420">](docs/media/paris-musette.mp3) |
| **Harmonium** (Bellows) | chords | [<img src="docs/media/harmonium.png" width="420">](docs/media/harmonium.mp3) |
| **Blues Harp** (Bellows) | lead | [<img src="docs/media/blues-harp.png" width="420">](docs/media/blues-harp.mp3) |
| **Tango Reeds** (Bellows) | comp | [<img src="docs/media/tango-reeds.png" width="420">](docs/media/tango-reeds.mp3) |
| **Reed Bass** (Bellows) | bass | [<img src="docs/media/reed-bass.png" width="420">](docs/media/reed-bass.mp3) |
| **Musette Waltz** (Bellows) | waltz | [<img src="docs/media/musette-waltz.png" width="420">](docs/media/musette-waltz.mp3) |
| **Drone Box** (Bellows) | drone | [<img src="docs/media/drone-box.png" width="420">](docs/media/drone-box.mp3) |
| **Grand Bellows** (Bellows) | cadence | [<img src="docs/media/grand-bellows.png" width="420">](docs/media/grand-bellows.mp3) |
| **Piccolo Reed** (Bellows) | lead | [<img src="docs/media/piccolo-reed.png" width="420">](docs/media/piccolo-reed.mp3) |
| **Cupped Hands** (Bellows) | chords | [<img src="docs/media/cupped-hands.png" width="420">](docs/media/cupped-hands.mp3) |
| **Busker** (Bellows) | funk | [<img src="docs/media/busker.png" width="420">](docs/media/busker.mp3) |
| **Shoreline** (Undertow) | drone | [<img src="docs/media/shoreline.png" width="420">](docs/media/shoreline.mp3) |
| **Night Swell** (Undertow) | chords | [<img src="docs/media/night-swell.png" width="420">](docs/media/night-swell.mp3) |
| **Spray Lead** (Undertow) | lead | [<img src="docs/media/spray-lead.png" width="420">](docs/media/spray-lead.mp3) |
| **Breaker Bass** (Undertow) | bass | [<img src="docs/media/breaker-bass.png" width="420">](docs/media/breaker-bass.mp3) |
| **Tide Pool** (Undertow) | arp | [<img src="docs/media/tide-pool.png" width="420">](docs/media/tide-pool.mp3) |
| **Spindrift** (Undertow) | steps | [<img src="docs/media/spindrift.png" width="420">](docs/media/spindrift.mp3) |
| **Sea Hum** (Undertow) | pedal | [<img src="docs/media/sea-hum.png" width="420">](docs/media/sea-hum.mp3) |
| **Storm Surge** (Undertow) | hits | [<img src="docs/media/storm-surge.png" width="420">](docs/media/storm-surge.mp3) |
| **Riptide** (Undertow) | breaths | [<img src="docs/media/riptide.png" width="420">](docs/media/riptide.mp3) |
| **Deep Current** (Undertow) | cadence | [<img src="docs/media/deep-current.png" width="420">](docs/media/deep-current.mp3) |
| **Fiddlehead** (Fern) | solo | [<img src="docs/media/fiddlehead.png" width="420">](docs/media/fiddlehead.mp3) |
| **Koch Organ** (Fern) | chords | [<img src="docs/media/koch-organ.png" width="420">](docs/media/koch-organ.mp3) |
| **Endless Frond** (Fern) | drone | [<img src="docs/media/endless-frond.png" width="420">](docs/media/endless-frond.mp3) |
| **Bramble Lead** (Fern) | lead | [<img src="docs/media/bramble-lead.png" width="420">](docs/media/bramble-lead.mp3) |
| **Ratio Bells** (Fern) | arp | [<img src="docs/media/ratio-bells.png" width="420">](docs/media/ratio-bells.mp3) |
| **Frond Bass** (Fern) | bass | [<img src="docs/media/frond-bass.png" width="420">](docs/media/frond-bass.mp3) |
| **Stair Keys** (Fern) | comp | [<img src="docs/media/stair-keys.png" width="420">](docs/media/stair-keys.mp3) |
| **Moss Pad** (Fern) | pedal | [<img src="docs/media/moss-pad.png" width="420">](docs/media/moss-pad.mp3) |
| **Spore Pluck** (Fern) | steps | [<img src="docs/media/spore-pluck.png" width="420">](docs/media/spore-pluck.mp3) |
| **Thicket** (Fern) | rub | [<img src="docs/media/thicket.png" width="420">](docs/media/thicket.mp3) |
| **Clockwork** (Ratchet) | chords | [<img src="docs/media/clockwork.png" width="420">](docs/media/clockwork.mp3) |
| **Phase Drift** (Ratchet) | drone | [<img src="docs/media/phase-drift.png" width="420">](docs/media/phase-drift.mp3) |
| **Rhythm to Tone** (Ratchet) | lead | [<img src="docs/media/rhythm-to-tone.png" width="420">](docs/media/rhythm-to-tone.mp3) |
| **Gear Bass** (Ratchet) | bass | [<img src="docs/media/gear-bass.png" width="420">](docs/media/gear-bass.mp3) |
| **Tick Arp** (Ratchet) | arp | [<img src="docs/media/tick-arp.png" width="420">](docs/media/tick-arp.mp3) |
| **Ratchet Roll** (Ratchet) | hits | [<img src="docs/media/ratchet-roll.png" width="420">](docs/media/ratchet-roll.mp3) |
| **Telegraph** (Ratchet) | lead | [<img src="docs/media/telegraph.png" width="420">](docs/media/telegraph.mp3) |
| **Hailstones** (Ratchet) | chords | [<img src="docs/media/hailstones.png" width="420">](docs/media/hailstones.mp3) |
| **Escapement** (Ratchet) | cadence | [<img src="docs/media/escapement.png" width="420">](docs/media/escapement.mp3) |
| **Zipper Bass** (Ratchet) | acid | [<img src="docs/media/zipper-bass.png" width="420">](docs/media/zipper-bass.mp3) |
| **Ping Pong** (Bounce) | arp | [<img src="docs/media/ping-pong.png" width="420">](docs/media/ping-pong.mp3) |
| **Marble Drop** (Bounce) | spell | [<img src="docs/media/marble-drop.png" width="420">](docs/media/marble-drop.mp3) |
| **Steel Rain** (Bounce) | chords | [<img src="docs/media/steel-rain.png" width="420">](docs/media/steel-rain.mp3) |
| **Tom Rebound** (Bounce) | bass | [<img src="docs/media/tom-rebound.png" width="420">](docs/media/tom-rebound.mp3) |
| **Superball** (Bounce) | lead | [<img src="docs/media/superball.png" width="420">](docs/media/superball.mp3) |
| **Loose Change** (Bounce) | count | [<img src="docs/media/loose-change.png" width="420">](docs/media/loose-change.mp3) |
| **Hand Patter** (Bounce) | beat | [<img src="docs/media/hand-patter.png" width="420">](docs/media/hand-patter.mp3) |
| **Icicle Keys** (Bounce) | nocturne | [<img src="docs/media/icicle-keys.png" width="420">](docs/media/icicle-keys.mp3) |
| **Moon Bounce** (Bounce) | drone | [<img src="docs/media/moon-bounce.png" width="420">](docs/media/moon-bounce.mp3) |
| **Popcorn** (Bounce) | arp | [<img src="docs/media/popcorn.png" width="420">](docs/media/popcorn.mp3) |
| **Sierpinski** (Life) | solo | [<img src="docs/media/sierpinski.png" width="420">](docs/media/sierpinski.mp3) |
| **Rule 30 Organ** (Life) | chords | [<img src="docs/media/rule-30-organ.png" width="420">](docs/media/rule-30-organ.mp3) |
| **Traffic** (Life) | arp | [<img src="docs/media/traffic.png" width="420">](docs/media/traffic.mp3) |
| **Glider Bass** (Life) | bass | [<img src="docs/media/glider-bass.png" width="420">](docs/media/glider-bass.mp3) |
| **Mutant Haze** (Life) | drone | [<img src="docs/media/mutant-haze.png" width="420">](docs/media/mutant-haze.mp3) |
| **Cell Bells** (Life) | spell | [<img src="docs/media/cell-bells.png" width="420">](docs/media/cell-bells.mp3) |
| **Rule 54 Lead** (Life) | lead | [<img src="docs/media/rule-54-lead.png" width="420">](docs/media/rule-54-lead.mp3) |
| **Cluster Cells** (Life) | pedal | [<img src="docs/media/cluster-cells.png" width="420">](docs/media/cluster-cells.mp3) |
| **Blip Grid** (Life) | count | [<img src="docs/media/blip-grid.png" width="420">](docs/media/blip-grid.mp3) |
| **Bit Storm** (Life) | hits | [<img src="docs/media/bit-storm.png" width="420">](docs/media/bit-storm.mp3) |
| **Tight Drum** (Mesh) | hits | [<img src="docs/media/tight-drum.png" width="420">](docs/media/tight-drum.mp3) |
| **Talking Skin** (Mesh) | bass | [<img src="docs/media/talking-skin.png" width="420">](docs/media/talking-skin.mp3) |
| **Sheet Metal** (Mesh) | hits | [<img src="docs/media/sheet-metal.png" width="420">](docs/media/sheet-metal.mp3) |
| **Glass Plate** (Mesh) | drone | [<img src="docs/media/glass-plate.png" width="420">](docs/media/glass-plate.mp3) |
| **Mallet Mesh** (Mesh) | chords | [<img src="docs/media/mallet-mesh.png" width="420">](docs/media/mallet-mesh.mp3) |
| **Oil Drum** (Mesh) | arp | [<img src="docs/media/oil-drum.png" width="420">](docs/media/oil-drum.mp3) |
| **Skin Kit** (Mesh) | beat | [<img src="docs/media/skin-kit.png" width="420">](docs/media/skin-kit.mp3) |
| **Brushed Steel** (Mesh) | rub | [<img src="docs/media/brushed-steel.png" width="420">](docs/media/brushed-steel.mp3) |
| **Block Tones** (Mesh) | steps | [<img src="docs/media/block-tones.png" width="420">](docs/media/block-tones.mp3) |
| **Thump Bass** (Mesh) | funk | [<img src="docs/media/thump-bass.png" width="420">](docs/media/thump-bass.mp3) |
| **Open Strings** (Sympathy) | chords | [<img src="docs/media/open-strings.png" width="420">](docs/media/open-strings.mp3) |
| **Tanpura** (Sympathy) | drone | [<img src="docs/media/tanpura.png" width="420">](docs/media/tanpura.mp3) |
| **Pedal Down** (Sympathy) | arp | [<img src="docs/media/pedal-down.png" width="420">](docs/media/pedal-down.mp3) |
| **Rub** (Sympathy) | rub | [<img src="docs/media/rub.png" width="420">](docs/media/rub.mp3) |
| **Steel Bass** (Sympathy) | bass | [<img src="docs/media/steel-bass.png" width="420">](docs/media/steel-bass.mp3) |
| **Halo Strings** (Sympathy) | swell | [<img src="docs/media/halo-strings.png" width="420">](docs/media/halo-strings.mp3) |
| **Iron Chimes** (Sympathy) | pedal | [<img src="docs/media/iron-chimes.png" width="420">](docs/media/iron-chimes.mp3) |
| **Snap Wire** (Sympathy) | funk | [<img src="docs/media/snap-wire.png" width="420">](docs/media/snap-wire.mp3) |
| **Rosin** (Sympathy) | bowing | [<img src="docs/media/rosin.png" width="420">](docs/media/rosin.mp3) |
| **Bridge Buzz** (Sympathy) | meend | [<img src="docs/media/bridge-buzz.png" width="420">](docs/media/bridge-buzz.mp3) |
| **Monsoon** (Squall) | chords | [<img src="docs/media/monsoon.png" width="420">](docs/media/monsoon.mp3) |
| **Howl** (Squall) | lead | [<img src="docs/media/howl.png" width="420">](docs/media/howl.mp3) |
| **Tin Roof** (Squall) | arp | [<img src="docs/media/tin-roof.png" width="420">](docs/media/tin-roof.mp3) |
| **Far Front** (Squall) | drone | [<img src="docs/media/far-front.png" width="420">](docs/media/far-front.mp3) |
| **Gale Bass** (Squall) | bass | [<img src="docs/media/gale-bass.png" width="420">](docs/media/gale-bass.mp3) |
| **Hail Shower** (Squall) | steps | [<img src="docs/media/hail-shower.png" width="420">](docs/media/hail-shower.mp3) |
| **Drizzle** (Squall) | waltz | [<img src="docs/media/drizzle.png" width="420">](docs/media/drizzle.mp3) |
| **Twister** (Squall) | drone | [<img src="docs/media/twister.png" width="420">](docs/media/twister.mp3) |
| **Thunderclap** (Squall) | dynamics | [<img src="docs/media/thunderclap.png" width="420">](docs/media/thunderclap.mp3) |
| **Rising Storm** (Squall) | swell | [<img src="docs/media/rising-storm.png" width="420">](docs/media/rising-storm.mp3) |
| **Old Cassette** (Rust) | chords | [<img src="docs/media/old-cassette.png" width="420">](docs/media/old-cassette.mp3) |
| **Melting Lead** (Rust) | lead | [<img src="docs/media/melting-lead.png" width="420">](docs/media/melting-lead.mp3) |
| **Dub Plate** (Rust) | bass | [<img src="docs/media/dub-plate.png" width="420">](docs/media/dub-plate.mp3) |
| **Burial** (Rust) | drone | [<img src="docs/media/burial.png" width="420">](docs/media/burial.mp3) |
| **Tape Bells** (Rust) | arp | [<img src="docs/media/tape-bells.png" width="420">](docs/media/tape-bells.mp3) |
| **Warped Pad** (Rust) | chords | [<img src="docs/media/warped-pad.png" width="420">](docs/media/warped-pad.mp3) |
| **Reel Pluck** (Rust) | arp | [<img src="docs/media/reel-pluck.png" width="420">](docs/media/reel-pluck.mp3) |
| **Worn Sub** (Rust) | acid | [<img src="docs/media/worn-sub.png" width="420">](docs/media/worn-sub.mp3) |
| **Power Cut** (Rust) | hits | [<img src="docs/media/power-cut.png" width="420">](docs/media/power-cut.mp3) |
| **Thrift Organ** (Rust) | comp | [<img src="docs/media/thrift-organ.png" width="420">](docs/media/thrift-organ.mp3) |
| **Gathering** (Huddle) | chords | [<img src="docs/media/gathering.png" width="420">](docs/media/gathering.mp3) |
| **Fireflies** (Huddle) | drone | [<img src="docs/media/fireflies.png" width="420">](docs/media/fireflies.mp3) |
| **Restless** (Huddle) | chords | [<img src="docs/media/restless.png" width="420">](docs/media/restless.mp3) |
| **Snap Lead** (Huddle) | lead | [<img src="docs/media/snap-lead.png" width="420">](docs/media/snap-lead.mp3) |
| **Huddle Bass** (Huddle) | bass | [<img src="docs/media/huddle-bass.png" width="420">](docs/media/huddle-bass.mp3) |
| **Slow Accord** (Huddle) | cadence | [<img src="docs/media/slow-accord.png" width="420">](docs/media/slow-accord.mp3) |
| **Quick Lock** (Huddle) | arp | [<img src="docs/media/quick-lock.png" width="420">](docs/media/quick-lock.mp3) |
| **Scatter** (Huddle) | steps | [<img src="docs/media/scatter.png" width="420">](docs/media/scatter.mp3) |
| **Push Pull** (Huddle) | solo | [<img src="docs/media/push-pull.png" width="420">](docs/media/push-pull.mp3) |
| **Crowd Brass** (Huddle) | comp | [<img src="docs/media/crowd-brass.png" width="420">](docs/media/crowd-brass.mp3) |
| **Glass Shatter** (Shard) | arp | [<img src="docs/media/glass-shatter.png" width="420">](docs/media/glass-shatter.mp3) |
| **Broken Lead** (Shard) | lead | [<img src="docs/media/broken-lead.png" width="420">](docs/media/broken-lead.mp3) |
| **Chip Choir** (Shard) | chords | [<img src="docs/media/chip-choir.png" width="420">](docs/media/chip-choir.mp3) |
| **Skip Bass** (Shard) | bass | [<img src="docs/media/skip-bass.png" width="420">](docs/media/skip-bass.mp3) |
| **Data Rain** (Shard) | drone | [<img src="docs/media/data-rain.png" width="420">](docs/media/data-rain.mp3) |
| **Glitch Drums** (Shard) | beat | [<img src="docs/media/glitch-drums.png" width="420">](docs/media/glitch-drums.mp3) |
| **Rewind Pad** (Shard) | chords | [<img src="docs/media/rewind-pad.png" width="420">](docs/media/rewind-pad.mp3) |
| **Stutter Lead** (Shard) | riff | [<img src="docs/media/stutter-lead.png" width="420">](docs/media/stutter-lead.mp3) |
| **Crunch Keys** (Shard) | split | [<img src="docs/media/crunch-keys.png" width="420">](docs/media/crunch-keys.mp3) |
| **Dead Pixel** (Shard) | solo | [<img src="docs/media/dead-pixel.png" width="420">](docs/media/dead-pixel.mp3) |
| **Cave Drip** (Drip) | arp | [<img src="docs/media/cave-drip.png" width="420">](docs/media/cave-drip.mp3) |
| **Brook** (Drip) | chords | [<img src="docs/media/brook.png" width="420">](docs/media/brook.mp3) |
| **Plink Keys** (Drip) | lead | [<img src="docs/media/plink-keys.png" width="420">](docs/media/plink-keys.mp3) |
| **Bubble Bass** (Drip) | bass | [<img src="docs/media/bubble-bass.png" width="420">](docs/media/bubble-bass.mp3) |
| **Kettle** (Drip) | drone | [<img src="docs/media/kettle.png" width="420">](docs/media/kettle.mp3) |
| **Water Drum** (Drip) | hits | [<img src="docs/media/water-drum.png" width="420">](docs/media/water-drum.mp3) |
| **Dew Keys** (Drip) | nocturne | [<img src="docs/media/dew-keys.png" width="420">](docs/media/dew-keys.mp3) |
| **Faucet** (Drip) | breaths | [<img src="docs/media/faucet.png" width="420">](docs/media/faucet.mp3) |
| **Sonar Ping** (Drip) | spell | [<img src="docs/media/sonar-ping.png" width="420">](docs/media/sonar-ping.mp3) |
| **Rain Garden** (Drip) | rub | [<img src="docs/media/rain-garden.png" width="420">](docs/media/rain-garden.mp3) |
| **Breath Flute** (Haze) | lead | [<img src="docs/media/breath-flute.png" width="420">](docs/media/breath-flute.mp3) |
| **Fog Pad** (Haze) | chords | [<img src="docs/media/fog-pad.png" width="420">](docs/media/fog-pad.mp3) |
| **Spotlight** (Haze) | chords | [<img src="docs/media/spotlight.png" width="420">](docs/media/spotlight.mp3) |
| **Tide** (Haze) | drone | [<img src="docs/media/tide.png" width="420">](docs/media/tide.mp3) |
| **Steam Bass** (Haze) | bass | [<img src="docs/media/steam-bass.png" width="420">](docs/media/steam-bass.mp3) |
| **Mist Organ** (Haze) | comp | [<img src="docs/media/mist-organ.png" width="420">](docs/media/mist-organ.mp3) |
| **Whisper Choir** (Haze) | cadence | [<img src="docs/media/whisper-choir.png" width="420">](docs/media/whisper-choir.mp3) |
| **Air Pluck** (Haze) | funk | [<img src="docs/media/air-pluck.png" width="420">](docs/media/air-pluck.mp3) |
| **Static Bloom** (Haze) | swell | [<img src="docs/media/static-bloom.png" width="420">](docs/media/static-bloom.mp3) |
| **Ghost Whistle** (Haze) | swoop | [<img src="docs/media/ghost-whistle.png" width="420">](docs/media/ghost-whistle.mp3) |
| **Prime Bells** (Spiral) | arp | [<img src="docs/media/prime-bells.png" width="420">](docs/media/prime-bells.mp3) |
| **Golden Gong** (Spiral) | hits | [<img src="docs/media/golden-gong.png" width="420">](docs/media/golden-gong.mp3) |
| **Root Drone** (Spiral) | drone | [<img src="docs/media/root-drone.png" width="420">](docs/media/root-drone.mp3) |
| **Fibonacci Pad** (Spiral) | chords | [<img src="docs/media/fibonacci-pad.png" width="420">](docs/media/fibonacci-pad.mp3) |
| **Series Morph** (Spiral) | chords | [<img src="docs/media/series-morph.png" width="420">](docs/media/series-morph.mp3) |
| **Odd Bass** (Spiral) | bass | [<img src="docs/media/odd-bass.png" width="420">](docs/media/odd-bass.mp3) |
| **Bronze Keys** (Spiral) | steps | [<img src="docs/media/bronze-keys.png" width="420">](docs/media/bronze-keys.mp3) |
| **Glint Lead** (Spiral) | lead | [<img src="docs/media/glint-lead.png" width="420">](docs/media/glint-lead.mp3) |
| **Stepped Chimes** (Spiral) | drone | [<img src="docs/media/stepped-chimes.png" width="420">](docs/media/stepped-chimes.mp3) |
| **Prime Blocks** (Spiral) | count | [<img src="docs/media/prime-blocks.png" width="420">](docs/media/prime-blocks.mp3) |
| **Orbit Pad** (Helix) | chords | [<img src="docs/media/orbit-pad.png" width="420">](docs/media/orbit-pad.mp3) |
| **Binaural Drone** (Helix) | drone | [<img src="docs/media/binaural-drone.png" width="420">](docs/media/binaural-drone.mp3) |
| **Helix Lead** (Helix) | lead | [<img src="docs/media/helix-lead.png" width="420">](docs/media/helix-lead.mp3) |
| **Pendulum** (Helix) | chords | [<img src="docs/media/pendulum.png" width="420">](docs/media/pendulum.mp3) |
| **Spiral Stair** (Helix) | arp | [<img src="docs/media/spiral-stair.png" width="420">](docs/media/spiral-stair.mp3) |
| **Turning Bass** (Helix) | bass | [<img src="docs/media/turning-bass.png" width="420">](docs/media/turning-bass.mp3) |
| **Spin Pluck** (Helix) | arp | [<img src="docs/media/spin-pluck.png" width="420">](docs/media/spin-pluck.mp3) |
| **Sway Pad** (Helix) | chords | [<img src="docs/media/sway-pad.png" width="420">](docs/media/sway-pad.mp3) |
| **Rotor Organ** (Helix) | comp | [<img src="docs/media/rotor-organ.png" width="420">](docs/media/rotor-organ.mp3) |
| **Vortex** (Helix) | swoop | [<img src="docs/media/vortex.png" width="420">](docs/media/vortex.mp3) |
| **Hold Note** (Bloom) | riff | [<img src="docs/media/hold-note.png" width="420">](docs/media/hold-note.mp3) |
| **Fifth Wail** (Bloom) | riff | [<img src="docs/media/fifth-wail.png" width="420">](docs/media/fifth-wail.mp3) |
| **Amp Wall** (Bloom) | chords | [<img src="docs/media/amp-wall.png" width="420">](docs/media/amp-wall.mp3) |
| **Clean Swell** (Bloom) | drone | [<img src="docs/media/clean-swell.png" width="420">](docs/media/clean-swell.mp3) |
| **Walk Up** (Bloom) | drone | [<img src="docs/media/walk-up.png" width="420">](docs/media/walk-up.mp3) |
| **Fuzz Bass** (Bloom) | bass | [<img src="docs/media/fuzz-bass.png" width="420">](docs/media/fuzz-bass.mp3) |
| **Clean Funk** (Bloom) | funk | [<img src="docs/media/clean-funk.png" width="420">](docs/media/clean-funk.mp3) |
| **High Scream** (Bloom) | riff | [<img src="docs/media/high-scream.png" width="420">](docs/media/high-scream.mp3) |
| **Overtone Wash** (Bloom) | chords | [<img src="docs/media/overtone-wash.png" width="420">](docs/media/overtone-wash.mp3) |
| **Crunch Stabs** (Bloom) | comp | [<img src="docs/media/crunch-stabs.png" width="420">](docs/media/crunch-stabs.mp3) |
| **Pure Choir** (Just) | chords | [<img src="docs/media/pure-choir.png" width="420">](docs/media/pure-choir.mp3) |
| **Still Organ** (Just) | cadence | [<img src="docs/media/still-organ.png" width="420">](docs/media/still-organ.mp3) |
| **Slow Settle** (Just) | cadence | [<img src="docs/media/slow-settle.png" width="420">](docs/media/slow-settle.mp3) |
| **Blue Seventh** (Just) | chords | [<img src="docs/media/blue-seventh.png" width="420">](docs/media/blue-seventh.mp3) |
| **Fifths Drone** (Just) | drone | [<img src="docs/media/fifths-drone.png" width="420">](docs/media/fifths-drone.mp3) |
| **Pure Strings** (Just) | swell | [<img src="docs/media/pure-strings.png" width="420">](docs/media/pure-strings.mp3) |
| **Clear Keys** (Just) | cadence | [<img src="docs/media/clear-keys.png" width="420">](docs/media/clear-keys.mp3) |
| **Calm Brass** (Just) | comp | [<img src="docs/media/calm-brass.png" width="420">](docs/media/calm-brass.mp3) |
| **Temper Sway** (Just) | rub | [<img src="docs/media/temper-sway.png" width="420">](docs/media/temper-sway.mp3) |
| **Warm Ratios** (Just) | chords | [<img src="docs/media/warm-ratios.png" width="420">](docs/media/warm-ratios.mp3) |
| **Summer Field** (Cicada) | drone | [<img src="docs/media/summer-field.png" width="420">](docs/media/summer-field.mp3) |
| **Night Cricket** (Cicada) | lead | [<img src="docs/media/night-cricket.png" width="420">](docs/media/night-cricket.mp3) |
| **Tick Tock** (Cicada) | arp | [<img src="docs/media/tick-tock.png" width="420">](docs/media/tick-tock.mp3) |
| **Rattle Bass** (Cicada) | bass | [<img src="docs/media/rattle-bass.png" width="420">](docs/media/rattle-bass.mp3) |
| **Cicada Choir** (Cicada) | chords | [<img src="docs/media/cicada-choir.png" width="420">](docs/media/cicada-choir.mp3) |
| **Seed Pod** (Cicada) | steps | [<img src="docs/media/seed-pod.png" width="420">](docs/media/seed-pod.mp3) |
| **Hornet Lead** (Cicada) | lead | [<img src="docs/media/hornet-lead.png" width="420">](docs/media/hornet-lead.mp3) |
| **Meadow Night** (Cicada) | drone | [<img src="docs/media/meadow-night.png" width="420">](docs/media/meadow-night.mp3) |
| **Wing Organ** (Cicada) | cadence | [<img src="docs/media/wing-organ.png" width="420">](docs/media/wing-organ.mp3) |
| **Chirp Pulse** (Cicada) | chords | [<img src="docs/media/chirp-pulse.png" width="420">](docs/media/chirp-pulse.mp3) |
| **Morning Field** (Corona) | drone | [<img src="docs/media/morning-field.png" width="420">](docs/media/morning-field.mp3) |
| **Cluster Hum** (Corona) | drone | [<img src="docs/media/cluster-hum.png" width="420">](docs/media/cluster-hum.mp3) |
| **Copper Sky** (Corona) | drone | [<img src="docs/media/copper-sky.png" width="420">](docs/media/copper-sky.mp3) |
| **Shortwave** (Corona) | drone | [<img src="docs/media/shortwave.png" width="420">](docs/media/shortwave.mp3) |
| **Low Siren** (Corona) | bass | [<img src="docs/media/low-siren.png" width="420">](docs/media/low-siren.mp3) |
| **Sun Lead** (Corona) | lead | [<img src="docs/media/sun-lead.png" width="420">](docs/media/sun-lead.mp3) |
| **Grit Bass** (Corona) | acid | [<img src="docs/media/grit-bass.png" width="420">](docs/media/grit-bass.mp3) |
| **Dusk Chord** (Corona) | solo | [<img src="docs/media/dusk-chord.png" width="420">](docs/media/dusk-chord.mp3) |
| **Static Ticks** (Corona) | count | [<img src="docs/media/static-ticks.png" width="420">](docs/media/static-ticks.mp3) |
| **Wire Lead** (Corona) | swoop | [<img src="docs/media/wire-lead.png" width="420">](docs/media/wire-lead.mp3) |
| **Flare Pluck** (Corona) | arp | [<img src="docs/media/flare-pluck.png" width="420">](docs/media/flare-pluck.mp3) |
| **Concert Stage** (Ivory) | dynamics | [<img src="docs/media/concert-stage.png" width="420">](docs/media/concert-stage.mp3) |
| **Recital Hall** (Ivory) | pedal | [<img src="docs/media/recital-hall.png" width="420">](docs/media/recital-hall.mp3) |
| **Studio Close** (Ivory) | chords | [<img src="docs/media/studio-close.png" width="420">](docs/media/studio-close.mp3) |
| **Parlour Grand** (Ivory) | waltz | [<img src="docs/media/parlour-grand.png" width="420">](docs/media/parlour-grand.mp3) |
| **Home Upright** (Ivory) | pedal | [<img src="docs/media/home-upright.png" width="420">](docs/media/home-upright.mp3) |
| **Felt Night** (Ivory) | nocturne | [<img src="docs/media/felt-night.png" width="420">](docs/media/felt-night.mp3) |
| **Saloon Upright** (Ivory) | waltz | [<img src="docs/media/saloon-upright.png" width="420">](docs/media/saloon-upright.mp3) |
| **Thunder Grand** (Ivory) | hits | [<img src="docs/media/thunder-grand.png" width="420">](docs/media/thunder-grand.mp3) |
| **Far Hall** (Ivory) | pedal | [<img src="docs/media/far-hall.png" width="420">](docs/media/far-hall.mp3) |
| **Even Grand** (Ivory) | cadence | [<img src="docs/media/even-grand.png" width="420">](docs/media/even-grand.mp3) |
| **Club Parlour** (Ivory) | comp | [<img src="docs/media/club-parlour.png" width="420">](docs/media/club-parlour.mp3) |
| **Walnut Bass** (Walnut) | bass | [<img src="docs/media/walnut-bass.png" width="420">](docs/media/walnut-bass.mp3) |
| **Thumb Funk** (Walnut) | funk | [<img src="docs/media/thumb-funk.png" width="420">](docs/media/thumb-funk.mp3) |
| **Singing Lead** (Walnut) | lead | [<img src="docs/media/singing-lead.png" width="420">](docs/media/singing-lead.mp3) |
| **Brass Section** (Walnut) | chords | [<img src="docs/media/brass-section.png" width="420">](docs/media/brass-section.mp3) |
| **Breathing Poly** (Walnut) | swell | [<img src="docs/media/breathing-poly.png" width="420">](docs/media/breathing-poly.mp3) |
| **Overdriven Organ** (Walnut) | comp | [<img src="docs/media/overdriven-organ.png" width="420">](docs/media/overdriven-organ.mp3) |
| **Round Sub** (Walnut) | hits | [<img src="docs/media/round-sub.png" width="420">](docs/media/round-sub.mp3) |
| **Poly Pluck** (Walnut) | arp | [<img src="docs/media/poly-pluck.png" width="420">](docs/media/poly-pluck.mp3) |
| **Ladder Ping** (Walnut) | steps | [<img src="docs/media/ladder-ping.png" width="420">](docs/media/ladder-ping.mp3) |
| **Old Strings** (Walnut) | chords | [<img src="docs/media/old-strings.png" width="420">](docs/media/old-strings.mp3) |
| **Parallel Fifths** (Walnut) | riff | [<img src="docs/media/parallel-fifths.png" width="420">](docs/media/parallel-fifths.mp3) |
| **Bass + Pad** (split and layer) | split | [<img src="docs/media/bass-pad.png" width="420">](docs/media/bass-pad.mp3) |
| **Velocity Keys** (velocity layer) | dynamics | [<img src="docs/media/velocity-keys.png" width="420">](docs/media/velocity-keys.mp3) |

## Features

- **8 parts.**
  - Each part has a MIDI channel (or omni), an engine, up to 32 voices, an amp envelope, level, pan and a bend range.
  - Each part plays Poly, Mono or Legato, with glide and a velocity curve.
  - Layer parts on one channel or spread them across channels. Split the keyboard with key ranges, layer by velocity, and transpose each part.
  - The Parts card is a mixer: mute, solo and a level fader on every row.
  - Copy and paste parts, and save or load single-part presets (right-click a part).
- **Engines.** One instrument per part, chosen from a list that grows. Each engine names up to 16 macro knobs.
  - **Analog:** two band-limited oscillators (saw, square with pulse width, triangle), a sub an octave down and noise, into a resonant filter (12 dB low-pass, band-pass or high-pass, or a 24 dB ladder low-pass) with its own envelope and key tracking.
  - **Opal:** four-operator FM in eight algorithms, with feedback, fine tuning per operator, a shared modulator envelope, a carrier decay and a fixed-frequency operator 4: electric pianos, bells, mallets, slap basses and metallic hits.
  - **Strand:** a plucked string with exact tuning on every key: the pick (noise to a soft pulse), where it's plucked, its hardness, how the highs die, how long it rings and how fast key-up mutes it, stiffness for metallic overtones, a guitar-like body and a second, detuned string: nylon and steel guitars, harp, koto, muted bass and kalimba.
  - **Prism:** additive synthesis you can watch: up to 64 partials shaped by tilt, odd/even and stretch, a comb of notches that slides through them, a fixed formant, a brightness decay that closes the top during the note, drift that makes each partial wander, and odd/even stereo spread: reeds, bells, phaser-like sweeps, shimmering pads and plucks.
  - **Glyph:** each note plays a small picture as sound, so it appears on the spectrogram: 50 built-in glyphs (A–Z, 0–9 and 14 shapes), read left to right at a set speed, 16 pixel rows a set number of semitones apart. Spell mode writes a word a letter per note (play legato; lift every key to start again), Key mode gives each key in the octave its own picture.
  - **Drawbar:** a tonewheel organ: nine drawbars (16' to 1') on slightly imperfect tonewheels that fold back at the top, single-trigger percussion (2nd or 3rd, Fast or Slow), key click, scanner vibrato and chorus (V1–V3, C1–C3), tonewheel leakage and tube-like drive: jazz comping, gospel, rock organ, flutes and left-hand bass.
  - **Squelch:** a one-oscillator bassline synth: a saw or an uneven square into a diode-style filter (18 dB an octave, resonance that squeals but keeps the bass), a decay-only filter envelope, accents (louder, brighter, and a sweep that climbs over consecutive accents) and slides in Legato mode: acid lines, rubbery basses and screaming leads.
  - **Chorale:** a synthetic singer: a glottal pulse with breath through five formants, in male, female and child voices. Vowel morphs between a, e, i, o, u, oo and mm; a Word walks a vowel sequence on every note ("o-a-i", "u-a"…); Ensemble turns each note into a small section; a delayed vibrato and Humanise keep it alive: choirs, vocal leads, talking basses and robot voices.
  - **Tine:** an electric piano, modelled rather than sampled: a hammer strikes four resonators (Rhodes-like tines with a bell, or Wurlitzer-like reeds) heard through a lopsided pickup. Soft notes are round; hard ones ring the bell and bark. The damper follows key-up and the sustain pedal, and the presets' tremolo is LFO 1 routed to Pan or Level.
  - **Kit:** an analog-style drum machine, one drum per key on the General MIDI map (C2 kick, D2 snare, F#2 and A#2 hats…, repeated every octave): a sweeping kick with click and drive, snare and toms with pitch drops, six-square metallic hats and cymbal, a three-burst clap and a cowbell. The closed hat chokes the open hat, harder hits are brighter, and every drum ends on its own and frees its voice.
  - **Hollow:** a struck, bowed or blown object built from up to 24 resonant modes. Material morphs wood (a marimba bar), glass (a plate) and metal (a bell-like plate) and how long their high modes ring; Size, Position, Hardness and Inharmonic shape it further. The bow is a friction model that sustains and sings, Bow pressure takes it from airy to scratchy, and Blow is breath noise tuned to the note. Struck notes ring out and free their voices.
  - **Swarm:** every note is a flock of up to 12 oscillators that fly in pitch and pan like starlings: scattered when the note starts, folded back onto it by Gravity and Cohesion, kept apart by Separation, swirling with Alignment and restless with Energy. Calm, it is a rich chorused unison; scattered, a swelling cluster; with Dispersal, a released chord bursts into a cloud as it fades.
  - **Orbit:** an oscillator that is a chaotic system (Lorenz, Rössler or a double-scroll circuit) run at the note's pitch. Order pulls it onto a clean orbit locked to the note; lower, the timbre flickers, growls and breaks into noisy bursts that never repeat. Chaos walks Rössler through its period doublings, so a held note can split into sub-harmonics.
  - **Velvet:** a 1970s string machine. Violin (a bright saw), Viola (a nasal pulse) and Cello (a dark saw an octave down) are locked to one phase, so on their own they never move; a three-phase ensemble chorus on every note makes them shimmer and spread in stereo.
  - **Scan:** a wavetable synth. Two oscillators scan six built-in tables of 32 waves (Classic, Pulse, Sync, Formant, Harmonic, Fold), smoothly or in steps, into a resonant 24 dB filter. Route an envelope, an LFO or velocity to Position in the Mod matrix to make the wave move. The tables are band-limited on every key, so high notes never alias.
  - **Kink:** phase distortion in the 1980s manner: a cosine read with a bent phase becomes a saw, a square, a pulse or a resonant "filter sweep" with no filter. DCW sets how far it bends, and its own envelope opens and closes it over the note. Two lines, each with an alternate wave for odd cycles, an interval, detune and a ring modulator: basses, brass, hollow keys and metallic bells.
  - **Compass:** vector synthesis. Four waves sit at the points of a diamond (North, East, South, West) and an X/Y position blends them. The position can travel a path during the note (a circle, a figure of eight, the diamond's edge, a straight sweep or a random wander), once, looping or bouncing, so one held chord slowly turns from one sound into another. Route an LFO or an envelope to X or Y in the Mod matrix for more movement, or a synced Global LFO to follow the tempo.
  - **Hammer:** an acoustic piano, grand or upright, built from its physics: stiff strings in ones, twos and threes whose overtones stretch sharp, a felt hammer that brightens as you play harder, the fast-then-slow decay and gentle beating of a note's strings, dampers (the top notes have none), a soundboard knock and a halo of open strings answering, louder with the sustain pedal down. The soft pedal (CC 67) strikes one string fewer, and softer; a key struck again while it rings adds to the ring instead of cutting it.
  - **Snap:** the funk clavinet: a metal tangent strikes a bright string, two pickups read it (bright, round, both, or out of phase for the hollow Thin sound) and the yarn stops it at key-up with a dull thump that is part of the groove. A felt Mute for dead plucks, four tone switches, a little amp grit and a wah you can play from the wheel or an envelope.
  - **Quill:** a harpsichord: each key plucks up to three strings (two 8' choirs a few cents apart and a 4' an octave up), their jacks one after another. The quill's hardness, the lute stop (a thin, nasal pluck near the end of the string) and the buff stop (felt for a dry pizzicato) set the colour, the case adds its ring, and every key-up gives the small tock of the jack falling back.
  - **Vibe:** struck metal bars. The vibraphone's tuned aluminium bars ring long over their tube resonators, and the motor opens and closes the tubes: a tremolo with its own phase and a slightly different speed on every note, so chords shimmer, and it spins down smoothly when you stop it. The glockenspiel's steel bars are bright and bell-like. Mallet hardness, where the bar is hit, and a damper that the sustain pedal holds off.
  - **Breath:** blown instruments: a flute, a clarinet and a pan pipe made from waveguides. A note has to be blown into life: too little breath gives only air, the tone builds up with a chiff from the tongue, slurred notes change fingers without a new attack, and pushing Overblow makes the note crack up to the next register (the octave on the flute, the twelfth on the clarinet). Route aftertouch to Breath and the wheel to Overblow in the Mod matrix to play it like a wind controller.
  - **Bow:** a bowed string, violin to double bass. The bow grips and slips on a waveguide string, so the note starts rough until the sawtooth-like stroke locks in. Bow near the bridge for a glassy sul ponticello or over the fingerboard for a soft flautando, press harder for grit, and let go: the string rings on once the bow lifts. A wooden body (Violin, Viola, Cello, Bass) colours it, and the body's open strings ring along with the notes they share. Route the wheel to Speed for swells, aftertouch to Pressure and LFO 1 to Pitch for vibrato in the Mod matrix.
  - **Fold:** west-coast synthesis. A modulator bends, pulses and folds a carrier, a wavefolder turns a sine bright and buzzy, and a low-pass gate (one vactrol opening a filter and a VCA together) pings with each hit and closes softly, the tail slowing as it falls. Hold it open for basses and leads, or let it ping for percussion that gets brighter the harder you play.
  - **Rip:** hard sync. A slave oscillator is reset by the master on every cycle, so the pitch stays put while a bright, vocal peak tears down the harmonics as the slave's own sweep falls. Every reset is band-limited, so even high notes stay clean. Mix in the master, ring-modulate the two for bells, or add a sub square for bass.
  - **Grain:** granular synthesis. Up to 24 tiny grains a note, read from eight built-in sounds (a sine that morphs to a saw, a choir, bells, strings, glass, an organ, air and a pulse), pile up into a cloud: Position picks the timbre, Scan walks through it while the note is held, and Spray, Scatter, Jitter, Octaves and Reverse loosen it from a steady tone into glitter. The note's pitch holds wherever the grains read. In Synchronous mode a grain starts on every cycle of the note, so the source becomes a formant you can move with Formant while the pitch stays.
  - **Pixel:** an 8-bit sound chip. Thin and hollow pulse leads (or a free width to sweep), the stepped 4-bit triangle bass, a saw, and noise from a shift register: hiss, or a short metallic loop. Ring and sync for clangy and tearing tones, tracker chords played as fast arpeggios on one note, laser and coin sweeps, and a crusher (Bits and Rate) for grit. With the crusher off even high notes stay clean and in tune.
  - **Lexi:** a talking chip in the spirit of the late-1970s learning toys. Each note speaks a word at the note's pitch through a 10-pole lattice filter at a low internal rate, so a melody sings words: buzzy, robotic, the frames stepping every 25 ms. Fourteen words (Ah, Ooh, One, Two, Three, Four, Hello, Yes, No, Morph, Go, Stop, Yeah, Synth); Cycle counts through them note by note, Key gives each key of the octave its own word. Slow it down, scrub it with an LFO, loop it, or crunch it to a few bits.
  - **Ether:** the two early electronic solo instruments, the theremin and the ondes. A pure, singing tone (the theremin's, or the ondes' sine, hollow, bowed and nasal stops) whose pitch lands like a hand: it scoops up into each note, lags and overshoots a leap, and grows a wide vibrato after a moment. It plays through the ondes' speakers: dripping springs, a gong that rings at its own pitches, or twelve strings that ring along with what you play.
  - **Jawari:** the sitar. A bright metal string whose curved bridge makes it buzz, the buzz blooming just after each pluck; two high drone strings struck with every note; and eleven sympathetic strings tuned to a raga on a tonic, ringing behind the melody when you play their notes. Bends and legato glides pull the ringing string (meend) without a new pluck, and a pulled string brightens a little.
  - **Bellows:** free reeds. An accordion with ten register switches and musette reeds that beat at the same speed on every key, a harmonica whose draw notes bend under hard breath, and a harmonium in its wooden box. Pressure is the bellows: route the mod wheel or your breath to it. Stradella buttons turn the low keys into the accordion's left hand (bass notes and chords), and the bellows can turn every few seconds with a small dip.
  - **Undertow:** pitched surf. Every held note is a sea that sings at its pitch, wave after wave: a dark swell, a bright crest where the note rings out, a hiss of foam, and the backwash dragging the pitch down a little before the calm. Waves differ from each other, the notes of a chord break at their own times, and a released note recedes on its backwash. Behind the knobs the wave itself rolls, with a dot where the note is.
  - **Fern:** fractal waveforms. One cycle is a simple shape (an arch, a ramp, a zigzag or steps) made of smaller copies of itself, level after level, so the spectrum repeats one family of partials at every scale: smooth and organ-like at low Depth, a fizzing, crystalline top as Depth and Roughness rise, bells at uneven Ratios. Fronds stacks copies of the seed's spectrum, and Zoom slides them upward for ever under a saw LFO; Leaf draws the cycle itself from squashed copies, as a fern draws its fronds. All additive, so nothing aliases. Behind the knobs the cycle being played is drawn.
  - **Ratchet:** pitch becomes rhythm. Every note is a stream of short pitched ticks at its own frequency divided down by a few octaves, so a held fifth ticks three against two and a major third five against four, drifting slowly apart as tempered intervals do (or locked by Snap). Raise the rate and the ticks fuse back into a tone at the note's pitch, with the accent pattern turning into sub-harmonics. Each stream walks a Euclidean accent pattern, so even one held note grooves; there is no tempo, only pitch. Behind the knobs every sounding note turns as a wheel of its steps.
  - **Bounce:** every note drops balls onto a small tuned surface (wood, glass, metal or a drum skin), and every impact rings it at the note's pitch. The bounces close up and soften like a ping-pong ball coming to rest, tok … tok .. tok . tk tk trrr, each slower hit duller as well as quieter, from closed-form physics: Height, Gravity and Bounciness set the rhythm. Up to eight scattered balls interleave into a shower of pings; Catch stops them when you lift the key. Behind the knobs the balls rise and fall over the surface.
  - **Life:** a cellular automaton plays the partials. Each note runs a row of up to 32 cells, each a partial that sounds while it lives, and the Rule (any of Wolfram's 256) rewrites the row at every step, so the spectrogram draws the automaton: Rule 90 from one cell is a Sierpinski triangle, Rule 30 a shell-like chaos, Rule 184 sliding traffic. The cells map to harmonics, odd harmonics or a ladder of equal steps; cells fade in and trail out without clicks; the same key and velocity always grow the same pattern, and Revive reseeds a row that dies or loops. Behind the knobs the automaton's recent rows scroll by.
  - **Mesh:** a small vibrating sheet, simulated as a grid of up to 12 × 12 masses on springs with clamped edges, tuned so its lowest mode is the note. Strike it with a soft beater or a hard stick, or rub it for as long as the key is held; move where it is hit and where it is heard from, give it the proportions of a square, an oblong or a long strip, stiffen it from a drumhead toward a metal plate, and warp its tension for bell-like modes. Pitch drop starts a hard hit sharp, like a tom. Behind the knobs the sheet's surface ripples, with the hit and listening points marked.
  - **Sympathy:** every note is a bank of up to 16 tuned resonators, like a string and its harmonics, plucked, struck or bowed. Notes held together ring each other's matching partials, the way a sitar's or a harp's open strings ring along: a fifth or an octave blooms on its shared harmonics as it holds, a second or a tritone beats, and Buzz turns the beating into a sitar-like rasp. A single note is plain. Reach sets how close two partials must be to ring each other, Coupling how strongly; the sustain pedal holds everything ringing and coupling, like a piano's. Behind the knobs each held note is a column of its partials, with glowing links between those ringing each other.
  - **Squall:** every note is a small storm in its key. Raindrops ping on the note's harmonics, a wind whistles at the note and bends with the gusts, and thunder rolls an octave below. Intensity takes it from a shower to a gale; when you let go, the wind dies first, then the rain thins.
  - **Rust:** every note writes one clean cycle onto a tiny tape loop and plays it round and round, and every pass wears the tape: the treble fades, the oxide saturates, dropouts eat holes, the loop prints through itself, hiss builds up and the transport starts to wow and flutter. A held note goes from crisp to warm to ruined in Life seconds, whatever its pitch; Fresh rewrites part of the clean cycle each pass, so the note settles at an age instead. Stop slows the tape to a halt after release.
  - **Huddle:** every note is a group of 2 to 16 oscillators spread around the note that pull on each other's phase, the way fireflies fall into step. They start as a beating cluster, clump into groups, then snap into one clean tone. Below half, Sync lets them pull but never lock; above half, they always lock, in a time from 10 s down to 50 ms that is the same on every note. Start them scattered or all in step (a bloom that gathers), and Let go lets them drift apart on release.
  - **Shard:** a pitched glitch. Every note is a buffer of an oscillator whose timbre changes along it, cut into shards a few milliseconds long, each a whole number of cycles. As it plays, each shard may repeat, play backwards, be skipped, stutter or drop out, by chance and as often as its knob says. Because every cut falls on a cycle, however broken the rhythm, the note stays in tune and the cuts don't click. Bits and Rate grind it down, and with Rate lock on Key the grind stays on the note's harmonics. Width lets the left and right glitch differently.
  - **Drip:** every note is a stream of water drops, each a tiny bubble ringing with a rising plink, tuned so you hear it on the note. Rate runs from a single drip in a cave to a babbling brook, Regular from random drops to a steady tap, and the drops' pitches spread around the note or snap to it, its octaves, its fifths or its harmonics. A pool under the drops rings at the note, a splash clicks as each one lands, and a hard note splashes a few extra drops. A brook stays about as loud as a drip.
  - **Haze:** every note is a row of narrow bands of noise sitting exactly on its harmonics. One knob, Bandwidth, moves the row from pure sine partials, through a living flutter and a breathy flute, to coloured wind where the bands touch, without a jump in loudness. Focus picks out some harmonics and keeps them clear and loud while the rest go hazy, Onset haze adds a breath at each note's start that clears over Settle, and Width makes the noise in left and right independent.
  - **Spiral:** an additive engine whose partials sit on a number series instead of the harmonic series: Harmonic, Prime, Fibonacci, Golden (powers of √φ) or Root (square roots). The note is always the lowest partial, so the pitch stays clear while the colour above changes: hollow primes, open Fibonacci bells, golden gongs, shimmering root clusters. Morph glides every partial from Series A to Series B, Fold drops the partials by octaves into a narrow span (primes become a just chord), and each partial decays on its own, the higher ones faster, like a struck bell.
  - **Helix:** each strand is a left and a right oscillator at the note whose phase difference keeps turning, so the tone circles around your head: L sits Twist/2 Hz above the note and R as far below, a binaural beat, while each ear alone stays steady. Up to six strands on octaves, harmonics or odd harmonics, each turning a Twist ratio faster than the last; Swing rocks to the far side and back instead. Guard keeps the mono sum alive (it never falls below Guard), and Fan starts each new note a golden angle further round, so chords don't spin together.
  - **Bloom:** a plucked string in front of a loud amp. The amp's sound travels back through the air and drives the string, so a held note fades, then a harmonic swells out of it and sings until you let go: the octave, the 3rd harmonic, the fundamental, or whichever the distance to the amp favours (Auto). Feedback is the loop gain at that harmonic, so 1 is the threshold, and the bloom always settles at Bloom level; it never runs away.
  - **Just:** a clean oscillator whose chords tune themselves. Hold a chord and every note glides a few cents toward a pure ratio with the others (thirds 14 cents flat, fifths 2 sharp), so the beating of equal temperament stops. Tune from the lowest note, the chord's root or a fixed key, in 5-limit or bluesier 7-limit ratios; every offset is measured from equal temperament, so a progression never drifts.
  - **Cicada:** insect song you can play. A membrane buckles in bursts of clicks (a cicada) or a scraper rubs a file of teeth (a cricket), at a rate tied to the note, and a hollow body rings at the note's pitch: low notes tick and rattle, high notes buzz. Each caller sings in calls that swell, speed up and rest, and up to eight callers per note, slightly out of step, turn one insect into a summer field.
  - **Corona:** a drone machine in the spirit of the analog ambient drone boxes. In Drone, every note is five oscillators you tune freely against it, from stacked octaves and fifths to clusters a few cents wide; each wanders on its own, so they beat and breathe, and FM chains them into grit. Siren is a little chaos box: a clock square bends, chops and randomly retunes a tone, from a slow wail to streams of beeps. Melodic is a tracked pair with a sub, for leads over the drone. All three go through a rough filter that buzzes at high resonance and sings on its own at the top, and a distortion you blend in.
  - **Ivory:** a realistic acoustic piano, a concert grand, a parlour grand or an upright, modelled down to the physics. Every key has one to three stiff strings with up to 96 overtones each, struck by a felt hammer that is a real mass on a nonlinear spring: hit harder and the contact gets shorter and the tone brighter, without any filter. The strings beat and fall in a fast-then-slow decay because they share a bridge; loud bass notes get the metallic knock of the strings' lengthwise waves. A soundboard and the lid colour it, heard from the bench, inside the lid or the hall. The dampers land by how fast you let go, slower in the bass, and the sustain pedal is continuous, so half-pedalling damps part way; held and pedalled strings ring in sympathy, even a key pressed silently. Mechanics adds the keybed, damper and pedal noises, and Character gives each key its own small unevenness. Ivory sets its own loudness from the hammer and ends its own notes, so the part's velocity and Release don't apply. Hammer, the lighter piano, stays for when you need many cheap voices.
  - **Walnut:** the classic three-oscillator monosynth of the 1970s, rebuilt as a polyphonic engine. Three oscillators (triangle, shark tooth, saw, square and two pulses; the third also has a reverse saw and noise) go through a mixer that drives a four-pole transistor ladder: Drive takes it from clean to growling, and its top quarter feeds the output back into the mixer. Emphasis thins the bass as it rises and sings into a sine at the top. The filter contour charges and discharges like a capacitor, so its attack is quick at first. Age sets how far the circuits are from ideal: each of eight voice cards has its own tuning, filter and timing tolerances, the oscillators drift slowly, low pulses droop, and a little of the other oscillators bleeds through. At 0 every voice is perfect. Analog is the clean, flexible subtractive engine; Walnut is one particular instrument, its filter and mixer overdriven the way the original is played, and it costs about three times the CPU.
  - **Sine:** a sine with a touch of harmonics, the simplest engine.
- **Clean voices.**
  - Sample-accurate notes.
  - Click-free voice stealing.
  - Sustain and soft pedals.
  - Smoothed level, pan, bend and controllers.
- **Expressive.** Mod wheel, channel and poly aftertouch, CC 74, CLAP/VST3 note expressions (per-note tuning, pressure, brightness), and MPE per part. Concert pitch from A4 = 415 to 466 Hz.
- **Modulation.** Each part has 2 mod envelopes, 2 LFOs (sine, triangle, saw, square, sample & hold; free in Hz or synced to the tempo; per note or free-running) and an 8-slot matrix. Route velocity, key, wheel, pressure, brightness, the LFOs, the envelopes or a random value per note to any macro, level, pan, pitch (±12 semitones) or the amp envelope's times.
- **Effects.** A master chorus, a stereo delay (free or synced to the tempo, with feedback, damping and ping-pong) and a reverb (size, decay, damping, pre-delay). Each part has a send to each effect. Put the effects in any order: each one also hears the effects before it, so a reverb after the delay reverberates its echoes.
- **The spectrogram.** A live log-frequency spectrogram of the output in three palettes (Magma, Aurora, Ember), with a hover readout. The **Parts** chip colours it by part: each frequency takes the colour of the part loudest there.
- **Presets.** 542 factory presets, at least nine for every engine, each with a sample. The menu groups them by engine, under the engine's colour, with a coloured dot on every preset; some are multis with splits and layers. Factory and user multi presets (JSON in `~/Library/Application Support/Synthmorph/Presets`), and part presets loaded into the selected part.
- **Play without a keyboard.** On-screen keys (Shift-click holds a note), plus the computer keys A W S E D F T G Y H U J K, with Z and X for octaves and 1–8 to pick a part. Notes from MIDI or the host light up on the keys in their part's colour.
- **Tooltips** on every knob say what it does.

## Getting started

Synthmorph builds on macOS (Apple Silicon and Intel). You need Rust (stable) from [rustup.rs](https://rustup.rs); Cargo fetches everything else.

```sh
git clone https://github.com/CiaccoDavide/dsp-synthmorph.git
cd dsp-synthmorph
cargo xtask bundle-universal synthmorph --release   # target/bundled/Synthmorph.{clap,vst3,app}
scripts/install-macos.sh                            # copies the CLAP and VST3 into ~/Library/Audio/Plug-Ins
```

There are three ways to play it:

| Version | What it is | Best for |
|---|---|---|
| **VST3 / CLAP plug-in** | an instrument inside your DAW | recording, automation, mixing with other tracks |
| **Standalone app** (`Synthmorph.app`) | the plug-in in its own window, no DAW | quick play with a fixed device |
| **Live app** (`synthmorph_live`) | its own audio and MIDI handling, an output picker, and it remembers your last session | playing live and practising |

### In a DAW (VST3 or CLAP)

1. Build and run `scripts/install-macos.sh` (above). It puts `Synthmorph.vst3` in `~/Library/Audio/Plug-Ins/VST3` and `Synthmorph.clap` in `~/Library/Audio/Plug-Ins/CLAP`, moving any older copy into a dated backup folder.
2. Rescan the plug-ins in your DAW, then load **Synthmorph** as an instrument on a MIDI track.
3. Play. With **Init**, part 1 (a sine) answers every MIDI channel. Pick a factory preset with ‹ and › in the header, or an engine on the Engine card.

| DAW | Format | Notes |
|---|---|---|
| Ableton Live | VST3 | Turn on *Settings → Plug-Ins → Use VST3 Plug-In User Folder*, then **Rescan**. |
| Bitwig Studio, Reaper, Studio One, FL Studio | CLAP or VST3 | CLAP carries per-note expressions (tuning, pressure, brightness) best. |
| Cubase, Nuendo | VST3 | |
| Logic Pro, GarageBand | — | Not yet: they need Audio Units. |

Every knob is a host parameter you can automate. The whole state (all 8 parts, modulation and effects) is saved with your project. To play different sounds from one track, use the parts' MIDI channels and key ranges (a split or layer preset such as **Bass + Pad**); to play them from several tracks, send each track to its part's channel.

### The standalone app

Double-click `target/bundled/Synthmorph.app`, or start it from a terminal to pick the devices:

```sh
open target/bundled/Synthmorph.app            # default output, 48 kHz, 512-sample buffer
target/bundled/Synthmorph.app/Contents/MacOS/Synthmorph \
    --output-device "MacBook Pro Speakers" --midi-input "Keystation" --period-size 256
target/bundled/Synthmorph.app/Contents/MacOS/Synthmorph --midi-input ""   # list the MIDI inputs
```

| Option | What it does |
|---|---|
| `--output-device NAME` | The output device (an empty or unknown name lists them). |
| `--midi-input NAME` | The MIDI keyboard to play from (an empty or unknown name lists them). Without it, play with the computer keys and the on-screen keys. |
| `--sample-rate HZ`, `--period-size FRAMES` | The rate (48000) and buffer size (512). A smaller buffer responds faster. |
| `--tempo BPM` | The tempo that synced LFOs and delays follow (120). |
| `--backend jack` | Use JACK instead of CoreAudio. |

`--help` lists the rest.

### The live app

```sh
cargo run --release -p synthmorph_live                          # default output, every MIDI input
cargo run --release -p synthmorph_live -- --list                # list the output devices
cargo run --release -p synthmorph_live -- --output "Headphones" --midi "Keystation" --period 256
```

It opens every MIDI input unless `--midi NAME` picks one (`--no-midi` opens none). Pick the output in the footer, and rescan with ↻. The last sound, part and view come back when it starts (`~/Library/Application Support/Synthmorph/live-session.json`). Copy `target/release/synthmorph_live` anywhere to run it outside the project.

### Showcase videos

Every factory preset has a 15-second piece written for what it does best: chords for pads, acid lines for acid basses, grooves for the kits, two hands for the pianos. There are also 20 songs of about 30 seconds, each played by 3 to 5 parts. The live app records them as videos (1440p, 30 fps, needs `ffmpeg`): one video per engine with every preset in turn, and one video of the songs.

```sh
scripts/record-showcase.sh                      # all of them, into ~/Movies/Synthmorph Showcase (resumes)
cargo run --release -p synthmorph_live -- --record walnut --out /tmp/v      # one engine (--engines lists the ids)
cargo run --release -p synthmorph_live -- --record songs --only "Late Night House"
cargo run --release -p synthmorph_demos -- --showcase /tmp/s [NAME...]     # the pieces as MP3 and spectrograms (--songs: the songs)
```

The recording is frame-locked, so it never drops a frame, however slow the machine. Each video gets a text file beside it with a title, a description and its YouTube chapters, one per preset or song. The chapters are also embedded in the MP4.

### Presets and files

- Your multi presets are JSON files in `~/Library/Application Support/Synthmorph/Presets`, and part presets are in its `Parts/` folder. All three versions share them.
- The manual ([PDF](docs/Synthmorph-Manual.pdf) or [Markdown](docs/MANUAL.md)) covers every screen, every engine and its knobs, and every factory preset.

## Controls

| Card | Controls |
|---|---|
| **Parts** | For each part: the power dot (**On**), engine, channel, **M**ute (Mute), **S**olo (Solo) (Cmd/Ctrl-click solos only that part), a level fader with the peak meter inside, and active voices. Click a row to edit that part; right-click it to copy, paste, load a part preset or save one. Part presets and paste bring the sound and keep the part's channel, ranges, mute and solo. |
| **Engine** | Titled with the part and its engine ("1 · Sine"). The engine dropdown (every engine, with a tooltip for each) and its macros, six to a row. Sine has Tone (adds the 2nd and 3rd harmonics) and Fine (±50 cents). Route the mod wheel, pressure or brightness to Tone in the Matrix to play it. Analog has Wave 1 and Wave 2 (Saw, Square, Triangle), PW (the squares' pulse width), Detune (oscillator 2, ±24 semitones; Shift-drag for cents), Mix (oscillator 1 to 2), Sub, Noise, Filter (LP 12, BP, HP, LP 24), Cutoff (at C4), Reso, Env amt (±8 octaves), Keytrack, and the filter envelope's F.Attack, F.Decay, F.Sustain and F.Release. Opal has Algorithm (1 to 8), Ratio 1, Ratio 2, Ratio 3 and Ratio 4 (0.5× to 16×), Level 2, Level 3 and Level 4 (brightness when an operator modulates, loudness when it's heard), Feedback (operator 4 on itself), Fine 2, Fine 3 and Fine 4 (±50 cents), the modulators' M.Decay and M.Sustain, C.Decay (the carriers other than operator 1 fade) and Op 4 fixed (operator 4 plays Ratio 4 × 400 Hz on every key). Strand has Pick (noise to a soft pulse), Position (where the string is plucked, bridge to middle), Hardness (how bright the pluck is; velocity adds to it), Damping (how much faster the highs die), Sustain (how long a held note rings), Mute (how fast key-up silences it), Stiffness (metallic, sharp overtones), Body (a guitar-like box) and Detune (a second string up to 10 cents sharp, set before the note). Prism has Partials (1 to 64), Tilt (the spectrum's slope), Odd/Even, Stretch (bell-like or gong-like partials), the comb's Comb (notch depth), Density (notches per octave) and Shift (slides them; route an LFO here), Formant and Fmt amt (a fixed resonance peak), B.Decay (the top partials close during the note), Drift and Drift rate (each partial wanders in pitch) and Spread (odd partials left, even right). Glyph has Mode (Fixed, Spell or Key), Glyph (which picture), Word (the word Spell mode spells), Speed (columns per second), Row step (semitones between pixel rows), Smear (the cross-fade between columns), Loop (once, or repeat while held), Normalise (dense columns no louder than sparse ones), Tilt (quieter high rows) and Shimmer (random detune per row). Drawbar has nine drawbars, 16', 5⅓', 8', 4', 2⅔', 2', 1⅗', 1⅓' and 1' (0 to 8, each step 3 dB), Perc (Off, 2nd or 3rd: a decaying harmonic on the first key of a phrase), Decay (Fast or Slow), Click (key contact noise), Vibrato (Off, V1–V3 vibrato, C1–C3 chorus), Drive (tube-like overdrive) and Leakage (the other tonewheels' faint hum). Squelch has Wave (Saw or Square), Tune (±12 semitones), Cutoff, Reso, Env mod (up to 5 octaves), Decay (the filter envelope), Accent (how much accented notes jump in level, brightness and sweep), Accent at (the velocity, as played, that counts as accented), Drive and Keytrack. Play it in Legato with Glide on Legato for slides. Chorale has Voice (Male, Female, Child), Vowel (a, e, i, o, u, oo, mm, morphing between neighbours), Word (a vowel sequence each note sings: a-o, o-a-i, u-a, i-e-a-o-u, mm-a, a-i, oo-a), Word time (each step), Size (the vocal tract), Tension (soft and breathy to pressed and bright), Breath, Vibrato, Vib rate, Vib delay, Ensemble (one singer to a small section) and Humanise (small random wobbles). Tine has Model (Tine or Reed), Hardness (the hammer: a brighter attack), Bell (the bright ring at the start of a tine note), Bark (the pickup growls on loud notes), Pickup (centred and hollow, or off-centre with more 2nd harmonic), Decay (how long notes ring), Damper (how fast key-up stops them), Beating (a slow beat in the upper modes) and Tone (a gentle low-pass); its tremolo is LFO 1 in the Mod matrix. Kit has Kick tune, Kick decay, Kick punch (the pitch sweep and click), Kick drive, Snare tune, Snappy (the snare's wires), Snare decay, Tom tune, Tom decay, Hat tone, Closed hat, Open hat and Cymbal (their decays), Clap (its tail), Tone (the whole kit, dark to bright) and Vel to tone (harder hits brighter and punchier). Hollow has Exciter (Strike, Bow or Blow), Material (wood, glass, metal and between), Size, Hardness (the mallet), Position (the edge is bright, the centre hollow), Bow pressure, Breath (air against the blown tone), Decay (scales every mode's ring), Release damp (how much key-up stops it), Inharmonic (toward a gong) and Modes (4 to 24). Swarm has Shape (Saw, Triangle, Sine), Birds (2 to 12 oscillators a note), Scatter (how wide the flock starts), Gravity (the pull back to the note), Cohesion (how close the birds stay), Separation (the smallest detune between them), Alignment (moving together, in swirls), Energy (restlessness), Speed max, Width (stereo), Tone (a gentle low-pass) and Dispersal (key-up scatters the flock again). Orbit has System (Lorenz, Rössler, Double scroll), Chaos (a simple orbit to full chaos), Order (wild to locked on the note), Output (X, Y, Z, XY, XZ: different waveforms), Tone, Drive, Speed (runs the attractor faster or slower: a different timbre, the same pitch) and Kick (how hard each note start knocks it off its orbit). Velvet has Violin, Viola and Cello (the three registers' levels), Tone (the output low-pass), Body (two fixed formant peaks), Ensemble (the chorus's depth and mix: 0 is the raw machine), Speed (the chorus rates), Width (the taps' stereo spread), Vel bright (harder notes open Tone) and Viola PW (the Viola pulse's width: route an LFO here for PWM). Scan has Bank (Classic, Pulse, Sync, Formant, Harmonic, Fold), Position (where in the table), Scan (Smooth or Step), Osc 2 (the balance of the two oscillators), Detune, Offset (oscillator 2 reads the table this far from Position), Sub (a sine an octave down), Cutoff, Reso, Keytrack, Vel cutoff (harder notes open the filter) and Bank 2 (oscillator 2's own table, or the Same). Compass has North, East, South and West (Off, Sine, Triangle, Saw, Square, Pulse, Organ, Reed, Vowel A, Vowel E, Vowel O, Bright, Noise), Interval (East and West play this far from the note), Detune (pulls each pair apart), X and Y (the position), Path (Hold, Circle, Eight, Diamond, N to S, W to E, Wander), Path time, Size (how far the path reaches), Loop (Once, Loop, Bounce), Cutoff, Reso, Vel cutoff and Phase (where along the path each note starts). Hammer has Piano (Grand or Upright), Hardness (the felt), Vel bright (how much harder playing brightens it), Stiffness (0 is perfectly harmonic, 2 is clangy), Unison (detune between a note's strings), Decay, Damper (how fast key-up stops a note), Soundboard (the knock), Resonance (the open strings' halo), Stretch (a tuner's stretch) and Tone (the lid). Snap has Pickup (Upper, Lower, Both, Thin), Tone (Soft, Medium, Treble, Bright), Mute (the felt strip), Sustain (how long a held note rings), Hardness (the tangent's strike; velocity adds to it), Thump (the knock at key-up), Damp (how fast key-up stops the note), Drive (amp grit), Wah (heel to toe) and Wah amt (0 is off). Quill has Registers (8', 8' + 8', 4', 8' + 4', 8' + 8' + 4'), 4' level, Spread (detune between the choirs), Quill (soft leather to hard quill), Pluck noise, Lute, Buff, Sustain (at middle C, shorter up high), Bright decay (the highs fade first), Damper (how fast key-up stops the strings), Jack thump, Stagger (the gap between the registers' plucks), Soundboard and Touch (how much velocity brightens the pluck; presets use the Flat curve). Vibe has Bar (Vibes, Glock), Mallet (soft yarn to hard plastic), Vel mallet (harder hits brighter), Strike (the edge to the centre), Click, Overtones, Ring (at middle C, shorter up high), Tube (the vibraphone's resonators), Motor (the tremolo's speed; 0 spins it down), Depth, Spread (how much each note's motor speed differs) and Damper (how fast key-up stops the bar). Breath has Model (Flute, Clarinet, Pan pipe, from the next note), Breath (how hard you blow), Blow-in and Blow-off (how fast the breath rises at the start and stops at key-up), Air (breath noise), Tongue (the chiff), Lip (focused to breathy; on the clarinet, a soft to a stiff reed), Overblow (toward the upper register, until the note jumps) and Bore (dark to bright). Bow has Body (Violin, Viola, Cello, Bass: the pitch still follows the key), Pressure (airy to scratchy), Position (near the bridge to over the fingerboard), Speed (louder and brighter), Bow-in and Lift (how fast the bow gets going and leaves the string), Ring (how long the string rings after the bow lifts), Brightness (gut to steel), Body amount, Rosin (the hair's grain), Bite (the accent of a hard key-press) and Sympathy (open strings ringing along). Fold has Mod ratio (the modulator as a multiple of the note: 0.25 to 7), Mod fine (detunes it), Mod shape (Sine, Triangle, Saw, Square), FM (bends the carrier's phase), AM (pulses its level), Shape (sine to triangle), Fold (how often the wave folds over), Symmetry (tilts the folds for even harmonics), Mod to fold (the modulator moves the fold), LPG mode (the gate closes the tone, the level, or both), Decay (how long the gate takes to close), Ping (strike and close, or stay open while held), Strike (how far a note opens it), Vel to strike (harder hits open it further) and Resonance. Rip has Wave (the slave you hear: Saw, Pulse, Triangle), Width (the pulse's), Sync (how far the slave sits above the master: where the peak sits), Sweep (how far a note pushes it at the start, up or down), Sweep attack and Sweep decay, Vel to sweep (harder notes rip further), Master wave (Saw, Pulse) and Master (hear the master too), Ring (master × slave: metallic), Sub (a square an octave down), Tone (a low-pass that follows the key a little), Resonance and Drive. Kink has Wave 1 and Wave 2 (Saw, Square, Pulse, Double, Saw-pulse, Reso 1–3), Wave 1b and Wave 2b (a second wave played on odd cycles, or None), DCW 1 and DCW 2 (how far each line bends: a sine at 0), Lines (line 1 to 2), Interval 2 (−1 oct, 0, +5th, +1 oct, +1 oct 5th), Detune, Ring (the ring modulator), the DCW envelope's DCW attack, DCW decay, DCW sustain and DCW release, DCW key (less bend on high notes) and Vel DCW (harder notes bend further). Grain has Source (Morph, Choir, Bells, Strings, Glass, Organ, Air, Pulse), Position (where in the source: the timbre), Scan (moves Position while the note is held), Size (each grain's length), Density (grains a second), Scatter (random timing), Spray (random position), Jitter (random pitch), Octaves (the chance of a grain an octave up or down), Window (Smooth, Gauss, Flat, Perc, Swell), Reverse (the chance of a backwards grain), Spread (random pan), Mode (Cloud or Synchronous) and Formant (Synchronous: moves the grains' content while the pitch stays). Pixel has Wave (Pulse, Triangle, Saw, Noise), Duty (12.5 %, 25 %, 50 %, 75 % or Free), Noise (Long hiss or a Short metallic loop), Ring and Sync (On or Off), Mod pitch (the ring's other oscillator, or the synced wave, this far from the note), Arp (Off, Octave, Fifth, Major, Minor, Maj7, Min7, Sus4, Dim, Oct up-down: a chord as a fast arpeggio on one note), Arp rate, Sweep and Sweep time (a pitch offset at each note's start that slides back to the note), Detune (a second copy, cents up), Bits (16 is clean), Rate (sample-and-hold; the top is off) and Width (the pulse's width when Duty is Free). Lexi has Word (Ah, Ooh, One, Two, Three, Four, Hello, Yes, No, Morph, Go, Stop, Yeah, Synth), Mode (Fixed; Cycle, the next word on each note, from Word through Count words and back to Word after a 2 s pause; Key, a word for each key of the octave from C), Count, Speed (without changing the pitch), Start (where in the word; route an LFO to scrub), End (Hold, Silence, Loop), Intonation (the word's own pitch contour; 0 is a monotone), Source (Chirp, Pulse, Saw), Hiss (breath in the voiced sounds), Size (every formant: below 1 is a bigger, darker voice), Rate (the internal sample rate; 8 kHz is the toy) and Crunch (bits for the filter and the output). Ether has Wave (Theremin, Sine, Hollow, Bowed, Nasal), Warmth (tube-like saturation), Octave (the tone an octave up), Air (breathy hiss), Formant and Body (a fixed resonance that doesn't follow the note), Hand (0 lands each pitch exactly, 1 lags and overshoots), Scoop (each note slides up from this far below), Vibrato, Vib rate and Vib delay (the vibrato waits that long, then grows in), Speaker (Direct, Springs, Gong, Palm) and Speaker mix. Jawari has Jawari (the bridge's buzz), Pluck (the plectrum's brightness), Position (where the string is struck), Damping, Sustain, Mute (how fast a released note stops), Sa (the tonic the drone and sympathetic strings are tuned to), Raga (Bilawal, Yaman, Khamaj, Kafi, Asavari, Bhairavi, Bhairav, Todi, Purvi, Marwa), Taraf and Taraf decay (the sympathetic strings), Chikari (the drone strings) and Body (the gourd). Bellows has Kind (Accordion, Harmonica, Harmonium), Register (Clarinet, Bassoon, Piccolo, Violin, Musette, Oboe, Organ, Tango, Accordion, Master), Musette (the beat speed of the detuned reeds, in Hz), Pressure (the bellows), Bright, Speak (how long a reed takes to start), Air, Chamber, Sag (hard pressure goes flat), Wear (fixed random tuning), Width, Buttons (Off, Stradella), Reversal (the bellows turn every so many seconds), Harp key and Hole bend (harmonica bends). Undertow has Wave period, Steepness (a gentle roll or a long rise and a crash), Start at (where in the wave a note begins), Variance, Stagger (how far apart a chord's notes break), Pitch, Voicing (Root, Octave, Fifth, Triad), Crest bright, Swell bright, Foam, Backwash, Drag (how far the pitch sinks in the backwash), Calm level and Width. Fern has Mode (Fronds, Leaf), Seed (Arch, Ramp, Zigzag, Steps), Depth, Roughness, Ratio, Branches, Twist (flips every other copy), Zoom, Unfurl (how long the detail takes to grow in), Tone and Width. Ratchet has Divide (octaves below the note: 0 is a tone, 6 a rhythm), Snap, Lock (Free, Shared), Steps, Hits, Rotate, Rests, Swing, Humanize, Grain (Click, Noise, Chirp), Grain pitch, Ring, Tone and Width. Bounce has Height, Gravity, Bounciness, Balls, Scatter, Surface (Wood, Glass, Metal, Skin), Ring, Hardness, Roll (the rumble as a ball settles), On release (Keep bouncing, Catch), Width and Tone. Life has Rule (0 to 255), Rate, Seed (Single, Key, Random), Cells, Edges (Ring, Walls), Layout (Harmonic, Odd, Ladder), Spacing, Tilt, Fade, Trail, Mutation, Revive and Width. Mesh has Size (nodes per side), Shape (Square, Oblong, Long), Excite (Strike, Rub), Hardness, Hit point and Listen point (0 is the centre, 1 near a corner), Decay, Damp highs, Stiffness, Warp, Pitch drop and Width. Sympathy has Exciter (Pluck, Strike, Bow), Hardness, Partials (4 to 16), Decay, Damping, Stretch, Coupling, Reach, Buzz, Damper, Tone and Width. Squall has Intensity, Rain, Wind, Thunder, Drops, Drop ring, Harmonics, Howl, Gust, Gust rate, Bend, Rumble, Width and Tone. Rust has Shape (Sine, Triangle, Saw, Square, Pulse), Life, Fresh, Dull, Drive, Dropouts, Print, Hiss, Wow, Flutter, Width, Stop and Tone. Huddle has Shape (Sine, Triangle, Saw, Pulse), Oscillators, Spread, Sync, Start (Scattered, Together), Jitter, Noise, Let go, Swell, Width and Tone. Shard has Wave (Saw-Square, Pulse, Fold, Sync), Morph (how much the timbre changes along the buffer), Length (the buffer) and Slice (each shard, rounded to whole cycles), the chances Repeat, Reverse, Skip, Stutter and Gap, Edge (a short crossfade at each cut), Bits, Rate, Rate lock (Key keeps the crush in tune, Free doesn't), Width and Tone. Drip has Rate (drops a second), Regular (random or a steady tap), Spread (how far the drops' pitches stray), Pitches (Free, Note, Octaves, Fifths, Harmonics), Chirp (how far each drop rises), Damp (how fast each drop dies), Pool (a ringing body at the note), Splash, Width and Tone. Haze has Bandwidth (pure tone to breath to wind), Partials, Tilt, Odd/Even, Focus at, Focus width and Focus amt (a spotlight that keeps some harmonics clear), Onset haze and Settle (a breath at the start), and Width. Spiral has Series A and Series B (Harmonic, Prime, Fibonacci, Golden, Root), Morph (from A to B), Partials, Tilt, Fold (octaves to fold into, 0 is off), Decay (60 s sustains), Decay tilt (the higher partials die faster), Shimmer (opposite detunes in left and right) and Spread (odd partials left, even right). Helix has Twist (Hz), Motion (Spin or Swing), Direction (Clockwise, Counter, Alternate), Strands, Harmonics (Unison, Octaves, Harmonics, Odd), Twist ratio, Tilt, Wave (Sine, Triangle, Saw), Width, Guard (the least the mono sum falls to), Start (the angle a note starts at), Fan (each new note further round) and Twist track (higher notes spin faster). Bloom has Pick, Position, Sustain, Drive (clean to thick), Tone (the speaker), Feedback (above 1 the note blooms), Distance (to the amp), Harmonic (Auto, 1, 2, 3, 4, 5, 6, 8), Onset (how long before the feedback comes in), Bloom level, Sway (the bloom wavers) and Mute (how fast a released note stops). Just has Reference (Lowest, Root, Key), Key, Ratios (5-limit, 7-limit), Strength (equal temperament to fully just), Retune (how fast held notes glide into tune), Timbre (sine, triangle, saw) and Tone. Cicada has Mode (Tymbal, Stridulate), Divide (body cycles per click: a buzz to ticking), Ribs (clicks per buckle), Body (how sharply the body rings), Click (raw clicks, for snap), Chorus (callers per note), Spread, Width, Phrase (how long a call is), Rise (how much it swells and speeds up), Rest, Stroke and Sweep (the scraper) and Jitter. Corona has Voice (Drone, Siren, Melodic), Wave (triangle to saw to square to a narrow pulse), Tune 2, Tune 3, Tune 4 and Tune 5 (the drone oscillators against the note; Tune 2 is oscillator B in Melodic), Drift, FM, the siren's Clock, Bend, Chop and Random, then Cutoff, Resonance, Peak (low-pass to band-pass) and Drive. Ivory has Piano (Concert, Parlour, Upright), Mic (Player, Close, Audience), Lid (Closed, Half, Open), Hammer, Dynamics (the range of hammer speeds your velocity covers), Unison, Stretch, Sustain, Damper, Resonance, Soundboard, Knock, Mechanics and Character. Walnut has Wave 1, Wave 2 and Wave 3 (Tri, Shark, Saw, Square, Wide, Narrow; Wave 3 has Rev saw for Shark, and Noise), Tune 2 and Tune 3 (against oscillator 1; Shift-drag for cents), Osc 2 and Osc 3 (their levels in the mixer), Drive (clean to growling; the top quarter feeds back), Cutoff (at C3), Emphasis, Contour (how far the filter contour opens it), F.Attack, F.Decay (also the release) and F.Sustain, Keytrack (0, 1/3, 2/3, 1) and Age (0 is ideal circuits). Long knob names shrink to fit their knob. The dice in the title sets the engine's macros at random. |
| **Voice** | Attack, Decay, Sustain, Release, Voices (polyphony), Transpose (±24 semitones). Mode (Poly, Mono: the newest key plays and releasing it returns to the one still held, Legato: overlapping notes don't restart the envelope). Glide (Off to 10 s; Poly glides from the last note played). Glide on (Always, or Legato: only while another key is held). Velocity (Soft, Linear, Hard, or Flat: every note at full velocity, for organs). The dice in the title randomizes the envelope, mode, glide and velocity curve (Voices and Transpose stay). |
| **Part** | Level (dB), Pan, Channel (Omni or 1–16). Bend (pitch-bend range in semitones). MPE (On: channel 1 is the master for every note, channels 2–16 play one note each) and MPE bend (their bend range). |
| **Range** | Key low and Key high (the keys the part plays, before transpose), Vel low and Vel high (the velocities, 1–127). Two parts with ranges side by side make a split; overlapping key ranges make a layer. |
| **Master** | The output level, and Tune (the frequency of A4). In the Play and FX views. |
| **Play / Mod / FX** | The three chips above the cards. **Mod** swaps Voice, Part, Range and Master for the three Mod cards; the Engine card stays. **FX** shows the sends and the effects. |
| **Envelopes** (Mod) | Two mod envelopes, rows 1 and 2: Attack, Decay, Sustain, Release. Each note gets its own. |
| **LFOs** (Mod) | Two LFOs, rows 1 and 2: Shape, Rate (Hz), Sync (Off, or 4 bars to 1/32 with triplets and dotted), Mode (Voice: restarts on each note; Global: one LFO for the part, running free). The BPM in the title (**Tempo**) is the tempo for synced LFOs and the delay when the host gives none (drag it; double-click resets). |
| **Sends** (FX) | How much of the selected part goes to the Chorus, the Delay and the Reverb. At 0 % the part stays dry. |
| **Chorus** (FX) | Rate (Hz), Depth, Level. |
| **Delay** (FX) | Time (when Sync is Off), Sync (4 bars to 1/32, triplets and dotted), Feedback, Damp (darker repeats), Ping-pong (repeats cross from side to side), Level. |
| **Reverb** (FX) | Size, Decay (the time to fall 60 dB), Damp (highs die first), Pre-delay, Level. |
| Effect titles (FX) | **<** and **>** move the effect earlier or later in the chain (the **Order** parameter); the cards read left to right in chain order. **On** / **Off** switches it (it fades out). |
| **Matrix** (Mod) | Eight routes: a **Source**, a destination (**Dest**) and an **Amount** from −100 % to +100 % (drag the bar; Shift for fine; double-click resets). Pitch amounts read in semitones. Routes to one destination add up, and a macro never leaves its range. |
| Header | Preset menu with previous/next and Save. The menu lists the multi presets (Save multi, Open folder, Rescan), then the selected part's actions: **Load into part** (part presets), **Save part** and **Init part** (a plain sound; the part's channel, ranges, mute and solo stay). **Panic** silences everything and lets go of held keys. **Randomize** gives every part that is on a random engine, macros, voice, modulation and sends, and new master effects; channels, levels, key ranges, polyphony and transpose stay. |
| Keyboard | Click to play, Shift-click to hold a note until you Shift-click it again. Keys held on any part light up in that part's colour. Computer keys: A–K play, Z / X change octave, 1–8 select a part. |

The Mod view, with Wobble Bass (a synced LFO on Tone, an envelope dropping the pitch into each note, velocity on Tone):

<img src="docs/media/mod-view.png" width="840">

The FX view, with Echo Pluck (a dotted-eighth ping-pong delay first, then the reverb; the chorus is off):

<img src="docs/media/fx-view.png" width="840">

MIDI: notes, pitch bend, mod wheel (CC 1), brightness (CC 74), channel and poly aftertouch, sustain (CC 64), soft pedal (CC 67), and all notes off (CC 120 and 123). Bend and controllers follow each note's own channel. In a plugin host, per-note tuning, pressure and brightness expressions reach the note they name.

## Performance

Microseconds of CPU per 512-sample block at 48 kHz, on one core of an Apple M2 Pro (median of 1000 blocks; real time is 10 667 µs):

| Engine | 1 voice | 8 voices | 8 parts × 16 voices |
|---|---|---|---|
| Sine | 15 | 73 | 1077 (10 % of real time) |
| Analog | 31 | 212 | 3313 (31 % of real time) |
| Opal | 35 | 210 | 3360 (32 % of real time) |
| Strand | 21 | 106 | 1604 (15 % of real time) |
| Prism | 49 | 344 | 5418 (51 % of real time) |
| Glyph | 14 | 54 | 755 (7 % of real time) |
| Drawbar | 25 | 141 | 2166 (20 % of real time) |
| Squelch | 30 | 182 | 2869 (27 % of real time) |
| Chorale | 22 | 119 | 1791 (17 % of real time) |
| Chorale, Ensemble | 26 | 154 | 2319 (22 % of real time) |
| Tine | 18 | 84 | 1250 (12 % of real time) |
| Kit (every voice a cymbal, its costliest drum) | 20 | 100 | 1499 (14 % of real time) |
| Hollow (bowed, 16 modes) | 45 | 302 | 4752 (45 % of real time) |
| Swarm | 26 | 152 | 2326 (22 % of real time) |
| Orbit | 19 | 102 | 1634 (15 % of real time) |
| Velvet | 34 | 210 | 3268 (31 % of real time) |
| Scan | 39 | 261 | 4072 (38 % of real time) |
| Kink | 24 | 135 | 2090 (20 % of real time) |
| Compass | 36 | 234 | 3629 (34 % of real time) |
| Hammer | 36 | 227 | 3417 (32 % of real time) |
| Snap | 23 | 124 | 1863 (17 % of real time) |
| Quill (8' + 8') | 24 | 123 | 1894 (18 % of real time) |
| Quill, 8' + 8' + 4' | 25 | 143 | 2215 (21 % of real time) |
| Vibe | 20 | 105 | 1580 (15 % of real time) |
| Breath | 19 | 94 | 1409 (13 % of real time) |
| Bow | 27 | 160 | 2461 (23 % of real time) |
| Fold | 41 | 277 | 4377 (41 % of real time) |
| Rip | 21 | 114 | 1738 (16 % of real time) |
| Grain | 28 | 158 | 2413 (23 % of real time) |
| Pixel | 18 | 83 | 1230 (12 % of real time) |
| Lexi | 20 | 98 | 1487 (14 % of real time) |
| Lexi, Rate 24 kHz | 20 | 107 | 1616 (15 % of real time) |
| Ether | 36 | 237 | 3756 (35 % of real time) |
| Ether, Palm speaker | 68 | 490 | 7855 (74 % of real time) |
| Jawari | 56 | 393 | 6254 (59 % of real time) |
| Bellows | 30 | 184 | 2878 (27 % of real time) |
| Bellows, Stradella chords | 27 | 262 | 4211 (39 % of real time) |
| Undertow | 41 | 260 | 4089 (38 % of real time) |
| Undertow, Triad | 46 | 302 | 4739 (44 % of real time) |
| Fern | 43 | 289 | 4479 (42 % of real time) |
| Fern, Leaf at Depth 8 | 86 | 609 | 9400 (88 % of real time) |
| Ratchet | 19 | 90 | 1321 (12 % of real time) |
| Bounce | 21 | 107 | 1611 (15 % of real time) |
| Bounce, 8 balls | 22 | 113 | 1695 (16 % of real time) |
| Life | 32 | 195 | 3021 (28 % of real time) |
| Life, Rule 30 scattered | 33 | 203 | 3122 (29 % of real time) |
| Mesh | 42 | 288 | 4465 (42 % of real time) |
| Sympathy | 42 | 247 | 4572 (43 % of real time) |
| Squall | 36 | 230 | 3592 (34 % of real time) |
| Rust | 37 | 245 | 3779 (35 % of real time) |
| Huddle | 42 | 275 | 4300 (40 % of real time) |
| Shard | 20 | 101 | 1499 (14 % of real time) |
| Drip | 27 | 116 | 1645 (15 % of real time) |
| Haze | 33 | 206 | 3223 (30 % of real time) |
| Spiral | 33 | 206 | 3214 (30 % of real time) |
| Helix | 18 | 81 | 1289 (12 % of real time) |
| Bloom | 31 | 188 | 2935 (28 % of real time) |
| Just | 18 | 69 | 983 (9 % of real time) |
| Cicada | 18 | 84 | 1239 (12 % of real time) |
| Corona | 37 | 247 | 3912 (37 % of real time) |
| Ivory | 236 | 529 | 6840 (64 % of real time) |
| Walnut | 99 | 730 | 11634 (109 % of real time) |
| Mesh, 12 × 12 stiff | 115 | 2540 | 45335 (425 % of real time) |
| Sympathy, bowed and coupled | 58 | 440 | 7593 (71 % of real time) |
| Squall, full storm | 35 | 226 | 3503 (33 % of real time) |
| Rust, every wear up | 40 | 251 | 3828 (36 % of real time) |
| Huddle, 16 saws a note | 60 | 427 | 6706 (63 % of real time) |
| Shard, every glitch on | 20 | 104 | 1529 (14 % of real time) |
| Drip, 400 drops a second | 46 | 363 | 5829 (55 % of real time) |
| Haze, 32 bands a note | 51 | 350 | 5488 (51 % of real time) |
| Spiral, 32 partials | 45 | 302 | 4686 (44 % of real time) |
| Helix, six saw strands | 27 | 166 | 2651 (25 % of real time) |
| Cicada, 8 callers | 18 | 85 | 1275 (12 % of real time) |
| Corona, Drone with FM and Drive | 47 | 324 | 5141 (48 % of real time) |
| Walnut, Drive 1 and Emphasis 0.8 | 93 | 691 | 11006 (103 % of real time) |
| Ivory, 32 keys under the pedal (one part) | | | 1562 (15 % of real time) |
| Grain, 24 grains a voice | 104 | 782 | 12496 (117 % of real time) |
| Prism, 64 partials | 85 | 619 | 9517 (89 % of real time) |

The three effects add about 33 µs per block while they play. Measure it with `cargo test --release -p synth-core --test perf -- --ignored --nocapture`.

## How it works

Each part sends its notes to a voice allocator, then to its engine, then to a per-voice amp envelope, and finally to level and pan. Every 32 samples each voice's mod matrix moves its macros, pitch, level, pan and envelope times. The parts are summed; each part's sends feed the master effects, which run in their chain order and add to the mix; then the master level scales it. The UI draws a spectrogram of the output computed on the audio thread, and talks to the engine only through atomics and lock-free rings. The details are in [docs/BLUEPRINT.md](docs/BLUEPRINT.md).

## Development

```sh
cargo test --workspace --release
cargo test -p synth-core --test no_alloc          # the audio thread never allocates
cargo clippy --workspace --all-targets --release
cargo run --release -p synthmorph_demos           # README samples (-- --gallery: every preset x phrase)
scripts/build-manual-media.sh && scripts/build-manual.sh   # the manual's pictures, then the PDF and docs/MANUAL.md
scripts/build-icon.sh                             # assets/icon from scripts/icon_svg.py
scripts/validate.sh                               # clap-validator + pluginval
cargo run --release -p synthmorph_live -- --demo chords --preset "Wide Layer" --screenshot /tmp/s.png --after 3
scripts/record-showcase.sh                        # the showcase videos (see Showcase videos)
```

Working with an agent? Start with [CLAUDE.md](CLAUDE.md) and [docs/prompts/00-kickoff.md](docs/prompts/00-kickoff.md).

## Project layout

```
crates/synth-core   DSP: voices, envelopes, engines, parts, the rack
crates/plugin       parameters, presets, demo phrases, the shared UI, CLAP/VST3 + standalone
crates/live         the live app (audio out, MIDI in, demo mode)
crates/demos        offline renderer for samples and the gallery
docs/               blueprint, decisions, phased plans, the manual, agent prompts, instrument specs
assets/icon/        the icon (SVG drawn by scripts/icon_svg.py, PNGs, .icns)
scripts/            install, validate, build the icon and the manual
.claude/skills/     task recipes for agents
```

## Roadmap

1. ~~The voice layer: mono, legato and glide; mod wheel and aftertouch; MPE; tuning.~~ Done.
2. ~~The rack: splits, layers, mute and solo, part presets.~~ Done.
3. ~~The UI: colour per part, multi and part presets in the header, hotkeys.~~ Done.
4. ~~Modulation: envelopes, LFOs and a matrix per part.~~ Done.
5. ~~The first real engine: Analog.~~ Done.
6. ~~Master effects: chorus, delay and reverb, with sends.~~ Done.
7. ~~Release: presets, manual, validation.~~ Done (1.0.0).

Then the instruments, from the specs in [docs/instruments](docs/instruments/README.md): Opal (FM), Strand (plucked string), Prism (additive), Glyph (spectrogram pictures), Drawbar (tonewheel organ), Squelch (acid bassline), Chorale (formant voice), Tine (electric piano), Kit (drum machine), Hollow (modal objects), Swarm (flocking oscillators), Orbit (chaotic attractor), Velvet (string machine), Scan (wavetable), Kink (phase distortion), Compass (vector synthesis), Hammer (acoustic piano), Snap (clavinet), Quill (harpsichord), Vibe (vibraphone and glockenspiel), Breath (blown flute, clarinet and pan pipe) and Bow (bowed strings), Fold (west-coast), Rip (hard sync), Grain (granular), Pixel (8-bit chip) and Lexi (LPC speech), Ether (theremin and ondes), Jawari (sitar), Bellows (free reeds), Undertow (pitched surf), Fern (fractal waveforms), Ratchet (pitch as rhythm), Bounce (bouncing balls), Life (cellular automaton), Mesh (2-D membrane), Sympathy (notes that ring each other), Squall (pitched weather), Rust (a wearing tape loop), Huddle (synchronising oscillators), Shard (a pitched glitch), Drip (water drops), Haze (tone to noise) Spiral (number-series spectra), Helix (a spinning stereo field), Bloom (guitar-amp feedback), Just (adaptive just intonation), Cicada (insect song), Corona (a drone machine), Ivory (a modelled acoustic piano) and Walnut (a classic three-oscillator monosynth) are done.

## License

MIT
