#!/usr/bin/env python3
"""Fill the generated parts of docs/manual/manual.html from the code, so the manual
can't drift from it. The data comes from `render_demos --manual-data` (every
parameter, every engine and its macros, every factory preset and its sample):

- <!-- BEGIN:engine:ID --> ... <!-- END:engine:ID -->  the engine's macro table;
- <!-- BEGIN:engine-index --> ... <!-- END:engine-index -->  every engine, its blurb and its page
  (each engine's first page carries data-anchor="engine-ID");
- <!-- BEGIN:presets --> ... <!-- END:presets -->      the factory preset pages;
- <!-- BEGIN:params --> ... <!-- END:params -->        the parameter list pages;
- <!-- BEGIN:perf --> ... <!-- END:perf -->              the CPU table, from the README's Performance section;
- <span data-version>X</span>                           the version;
- <span data-engines>N</span>, <span data-presets>N</span>  how many engines and factory presets.

The preset descriptions live here (DESCRIPTIONS). A factory preset without one, or a
description for a preset that no longer exists, stops the build.

    python3 scripts/manual_modules.py
"""
import html
import json
import re
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
HTML = ROOT / "docs/manual/manual.html"
PRESETS_PER_PAGE = 9
ENGINES_PER_PAGE = 27
PERF_PER_PAGE = 30
README = ROOT / "README.md"
# the first page also holds the introduction
PARAMS_FIRST_PAGE, PARAMS_PER_PAGE = 23, 24

# what each factory preset is, in a player's words
DESCRIPTIONS = {
    "Init": "The starting point: part 1 on the Sine engine, every effect at its default, no sends.",
    "Soft Organ": "A sine with its 2nd and 3rd harmonics and a slow swell. Sustains while you hold.",
    "Sine Pluck": "Short and percussive: the note dies away even while you hold it.",
    "Wide Layer": "Two Sine parts on the same keys, detuned ±7 cents and panned apart. A layer.",
    "Glide Lead": "One voice that slides into every note (Mono, 80 ms glide).",
    "Split Bass + Keys": "A mono bass below C4 and soft keys from C4 up, on one channel. A split.",
    "Wobble Bass": "A mono bass whose tone wobbles in sixteenths (a synced LFO) and drops into each note; harder notes are brighter.",
    "Analog Bass": "A saw over a square an octave down, plus the sub, through a ladder filter that snaps shut after each note.",
    "Saw Lead": "Two detuned saws, legato with a short glide and a light vibrato.",
    "Warm Pad": "Slow detuned saws through a soft low-pass that opens with the swell and drifts; the notes spread across the stereo field by key.",
    "Synth Brass": "The filter swells open on each chord; harder notes are brighter.",
    "Square Pluck": "A narrow square and a triangle an octave up, plucked by the filter envelope.",
    "Echo Pluck": "A pluck through a dotted-eighth ping-pong delay that feeds the reverb.",
    "Space Pad": "Slow detuned saws, widened by the chorus, in a long dark hall.",
    "PWM Strings": "Two squares whose pulse width an LFO sweeps, chorused: a warm string machine for chords.",
    "Night Wind": "Noise through a resonant band-pass that drifts and gusts; the key moves it a little. Hold notes.",
    "Laser Zap": "A screaming filter that snaps shut while the pitch falls an octave: a zap on every note.",
    "Chord Stab": "Short, bright saw chords that close at once; harder chords are brighter. For off-beat stabs.",
    "Noise Snap": "A noise burst over a falling triangle: a snare-like snap that follows the key.",
    "Chorus Keys": "Soft sine keys through the chorus, in a small room.",
    "Sub Drop": "A mono sine boom whose pitch falls an octave into each note (Env 1 to Pitch). Play single low notes.",
    "Sine Whistle": "A pure whistle an octave up, sliding between overlapping notes, with a gentle vibrato.",
    "Tremolo Keys": "Soft decaying keys pulsing in eighths (a synced LFO on Level); harder notes are brighter.",
    "Tin Lullaby": "Tiny, high plinks an octave up in a dotted-eighth echo, like a wind-up music box.",
    "Robot Chatter": "Hold a note: its pitch jumps at random in sixteenths and a fast LFO chops it into words.",
    "Glass EP": "The 1980s FM electric piano: a round body pair and a 14:1 tine pair. Harder notes ring the tine.",
    "Tubular Bell": "An inharmonic 1 : 3.5 bell whose upper partial fades before the body (C.Decay).",
    "FM Slap Bass": "A bright, slapped attack that drops to a round low end; Mono.",
    "Marimba": "A 1 : 4 mallet: a short, woody tick over a quickly fading tone.",
    "Crystal Pad": "Four slightly detuned sines side by side (algorithm 8), slow and wide, through chorus and reverb.",
    "Metal Clang": "Operator 4 fixed at 1128 Hz over three carriers: the same metallic clang on every key.",
    "Opal Horns": "A 1:1 stack with feedback whose brightness swells in with each chord, with a light vibrato: horns.",
    "Teak Block": "A 1 : 3.5 pair that dies in a quarter second: a hollow wooden block.",
    "Feedback Lead": "A buzzy lead an octave down from operator 4 feeding back into a 1:1 stack, gliding between overlapping notes. The mod wheel adds buzz.",
    "Opal Celesta": "Small, bright bells an octave up whose upper partial fades first.",
    "Dial Static": "Full feedback at 16x tears the sound into noise that comes and goes: a radio between stations. Hold notes.",
    "Nylon": "A soft pulse plucked over the middle of the string, through the body: a classical guitar.",
    "Steel Pick": "A noisy pick near the bridge that rings for seconds: an acoustic steel-string guitar.",
    "Harp": "The softest pick, round and long, left to ring after the key is let go; no body.",
    "Koto": "A bright pluck near the bridge, doubled by a second string 6 cents sharp.",
    "Muted Bass": "Short, dark and Mono: a picked, palm-muted bass.",
    "Kalimba": "A stiff, metallic tine: its overtones run sharp (Stiffness), with no body.",
    "Twelve String": "A bright, doubled steel course, 8 cents apart and chorused: a twelve-string guitar.",
    "Pizz Strings": "Short, round plucks through a big body, in a hall: plucked orchestral strings.",
    "Gut Bass": "A soft finger over the middle of the string and a deep body: a round upright bass.",
    "Bright Dulcimer": "Hard, bright hammers on doubled strings that ring on after key-up: a hammered dulcimer.",
    "Morning Dew": "Soft, slightly stiff drops an octave up, each panned somewhere new, in a ping-pong echo.",
    "Hollow Reed": "Odd partials only through a fixed formant at 1.5 kHz: a clarinet-like lead. Harder notes are brighter.",
    "Glass Bells": "Stretched partials, bell-like and inharmonic, whose top closes as each note rings.",
    "Comb Sweep": "A slow LFO slides the comb's notches through a bright pad: a phaser you can watch.",
    "Shimmer Pad": "64 partials, each wandering a little in pitch, odd and even spread apart; slow and wide.",
    "Spectral Pluck": "A bright spectrum whose upper partials close in 300 ms: a pluck made of partials.",
    "Even Pipes": "Mostly even partials through a high formant, in a big room: an airy octave pipe stop.",
    "Bronze Gong": "Squeezed partials that wander and close slowly: a long gong. Play single low notes.",
    "Formant Wah": "A synced LFO moves the formant through a bright spectrum in eighths: a wah lead, legato.",
    "Buzzsaw Bass": "All 64 partials at once, the top closing fast: a buzzing mono bass. Harder notes are brighter.",
    "Partial Drift": "Dark partials drifting far apart, odd left and even right, with a comb crawling through them. Hold notes.",
    "Spell Synthmorph": "Spell mode: each note writes the next letter of SYNTHMORPH on the spectrogram. Play legato; lift every key to start the word again.",
    "Full Organ": "Drawbars 888 000 000 with chorus and a little drive: the classic jazz and gospel organ.",
    "Jazz Perc": "888 000 000 with fast 3rd percussion: it strikes on detached chords, not on tied ones.",
    "Rock Organ": "Every drawbar out, driven hard, with chorus.",
    "Flute": "The 8' drawbar alone, with vibrato and no click: soft and pure.",
    "Gospel Bass": "838 000 000 in Mono, for left-hand bass lines.",
    "Chapel Stops": "608 605 003 with no drive, in a long, high hall: a chapel's stops.",
    "Ballad Perc": "008 400 000 with slow 2nd percussion and a gentle chorus, for ballad comping.",
    "Bubble Organ": "008 804 000, clicky and a little driven, cut short: off-beat bubble chords.",
    "Pipe Whistle": "000 408 006, only the high drawbars, with deep vibrato and a short glide: a piping whistle.",
    "Growl Swell": "888 640 000 with chorus: the mod wheel drives it from warm to a growl.",
    "Acid Line": "The classic acid line: a saw, high resonance, accents that squeal and slides between overlapping notes.",
    "Square Acid": "The square wave with lower resonance: rounder and darker.",
    "Rubber Bass": "Low resonance, a short decay and no accents: a plain, tight bass.",
    "Acid Scream": "Full resonance and drive with strong accents: lead territory.",
    "Filter Tide": "A bar-long LFO pulls a resonant filter open and shut over held notes.",
    "Sub Square": "The square, dark and driven, with a short blip of filter: a deep mono bass.",
    "Acid Rain": "Played as chords, each note its own resonant blip, into a dotted-eighth ping-pong echo.",
    "Chirp Lead": "High resonance, full keytracking and vibrato: a chirping lead that slides between overlapping notes.",
    "Zap Kit": "The filter slammed open and shut in 60 ms, ringing: zaps and ticks for drum patterns.",
    "Aah Choir": "A female choir singing \"a\", a small section on every note, with reverb.",
    "Ooh Pad": "A soft, dark male choir on \"oo\": low tension, a wide ensemble.",
    "Talking Bass": "A male voice saying \"u-a\" on every note of a bass line, in Mono.",
    "Soprano Lead": "A female lead singing \"a-i\", the vibrato coming in late.",
    "Robot Speech": "A child's voice running through every vowel, with no vibrato or wobble.",
    "Monk Drone": "A big, dark male section on a low \"o\", swelling in slowly; hold long notes or fifths.",
    "Small Voices": "A children's choir that hums, then opens to \"a\" on every chord; play slow four-part harmony.",
    "Hum Pluck": "A short hummed \"mm\", plucked like a string: for arpeggios and fast patterns.",
    "Whisper Pad": "A breathy, whispered pad drifting between \"a\" and \"e\"; hold soft chords.",
    "Wah Voice": "A pressed male voice going \"oo-a\" on every note, like a wah pedal; play riffs and bend the held notes.",
    "Suitcase": "A tine electric piano with a little bark and a stereo tremolo.",
    "Bell Keys": "A glassy tine piano: a bright bell on every note and almost no growl.",
    "Barking Tines": "Hard hammers and a lot of bark: soft chords stay round, hard ones growl.",
    "Reed Piano": "The reed model, slightly driven, with an amp tremolo.",
    "Soft Reed": "The reed model with soft hammers and a dark tone, for mellow comping.",
    "Tine Bass": "Low tines with growl and little bell, in Mono: a keyboard bass for the left hand.",
    "Music Box": "Tiny chiming tines two octaves up that ring on after you let go: for slow melodies and arpeggios.",
    "Wah Reed": "A barking reed piano whose tone quacks open on every note: play short, funky stabs.",
    "Dream Tines": "A shimmering, washed-out tine piano that rings long; play slowly and use the sustain pedal.",
    "Round Keys": "A soft, round tine piano with no growl: for jazz comping behind a soloist.",
    "Boom Kit": "A long, low kick, a soft snare and slow hats, for hip-hop.",
    "House Kit": "A short, punchy kick, bright hats and a clap.",
    "Electro Kit": "A tight snare, tight hats and higher toms, for electro funk.",
    "Sub Kick": "Only the kick, long and tuned low; the pitch wheel plays its notes.",
    "Dusty Kit": "A dark, dusty kit with a driven kick and dull hats, for lo-fi beats.",
    "Dry Kit": "Every drum cut as short as it goes, bright and very touch-sensitive: tight and dry.",
    "Hall Kit": "Big, slow drums in a large room: a long snare, deep toms and a washing cymbal.",
    "Clank Kit": "A harsh, metallic kit: a distorted kick, a noisy snare and low, clanging hats.",
    "Timbale Kit": "Everything tuned high and short: the kick a knock, the snare a ringing shell, the toms like hand drums.",
    "Wood Marimba": "A small wooden bar struck with a soft mallet.",
    "Glass Bowl": "A big glass bowl struck in its centre, ringing long.",
    "Bowed Metal": "A bowed metal plate whose material slowly drifts.",
    "Steel Flute": "A blown steel tube: metallic and airy.",
    "Gong Hit": "A big gong, its partials pushed far from harmonic.",
    "Thumb Piano": "Small plucked metal-wood tongues with a twangy edge: for gentle patterns and arpeggios.",
    "Singing Glass": "Glass bowed softly, a pure, singing tone that breathes; hold chords.",
    "Wood Pipe": "A breathy wooden pipe; play one line, slurring notes into each other.",
    "Tower Bells": "Large church-like bells that ring a long time: play single notes and let them sound.",
    "Log Drum": "A deep wooden knock with a round pitch: a percussive bass line.",
    "Murmuration": "A wide cloud of saws that folds onto each chord; harder notes scatter wider.",
    "Hive Lead": "A few agitated birds buzzing round the note.",
    "Calm Choir": "Triangles held close together: a smooth ensemble.",
    "Starling Drone": "Twelve restless sines swelling in slowly.",
    "Dispersal Pad": "A dark pad whose chords burst into a cloud when you let go.",
    "Flock Bass": "A thick, slightly detuned saw bass that plucks open on every note; play it in Mono.",
    "Homing Pluck": "A pluck that starts as a smeared cluster and snaps onto the note: for arpeggios.",
    "Dawn Chorus": "High sines that swoop into each note and scatter as you let go, like birds at sunrise; play short notes.",
    "Flutter Strings": "A wide, gently fluttering saw ensemble, for chord progressions.",
    "Locust Rise": "A dark cloud that grows brighter and more frantic the longer you hold it: a riser for transitions.",
    "Strange Bass": "A Rössler orbit with a little chaos: a gritty, alive bass.",
    "Butterfly Lead": "Lorenz, half tamed and driven: an unstable, vocal lead.",
    "Circuit Drone": "The double scroll barely held, its chaos drifting on a slow LFO.",
    "Period Doubling": "Each note splits into sub-harmonics as it holds (Env 1 raises Chaos).",
    "Spark Pluck": "A short pluck whose attack sparks and crackles before it settles on the note: for arpeggios.",
    "Scroll Bass": "A driven, squelchy bass that slides between overlapping notes; accents open it up.",
    "Storm Pad": "A dark, rumbling pad that slowly turns turbulent and calm again; hold chords.",
    "Static Hits": "Short, crackling chaotic blips with only a hint of pitch: percussion for sequences.",
    "Tame Keys": "Clean, organ-like keys when played softly that turn rough and unstable when hit hard.",
    "Velvet Ensemble": "Violin and cello through the full ensemble: the classic string machine.",
    "Slow Swell": "Viola and cello behind a dark Tone, swelling in and dying away slowly.",
    "Bright Section": "Violin and viola with Body up and Tone open, a quicker bow.",
    "Cello Bass": "The cello register alone, dark and round, mono with a short glide.",
    "Solo Viola": "The viola alone, narrow, with a soloist's vibrato from LFO 1.",
    "Shimmer Strings": "A nasal, shimmering string pad, its pulse width sweeping under a deep chorus; hold chords.",
    "String Stabs": "Short, bright string hits: play rhythmic stabs and chords.",
    "Static Strings": "The string machine with its chorus off: a flat, buzzy, organ-like tone for comping.",
    "Pizzicato": "Short plucked strings with a woody body: for arpeggios and staccato lines.",
    "Tidal Strings": "A string pad that slowly brightens and darkens like waves; hold long notes.",
    "Scan Pad": "Classic swept from sine toward saw by a slow Env 1, Osc 2 a little ahead.",
    "Vowel Bass": "The Formant bank thrown through its vowels on every note, the filter opening with it.",
    "Digital Bells": "The Harmonic bank in Step mode: harder notes pick brighter waves.",
    "Sync Lead": "The Sync bank swept by a slow LFO, Osc 2 detuned, mono with glide.",
    "Fold Sweep": "The Fold bank breathing on a very slow, free-running LFO.",
    "Fold Growl": "A growling bass that wobbles in time with the tempo; play it in Mono.",
    "Stepped Pulse": "Pulse waves that change shape at random on every sixteenth: a restless, glitchy arpeggio.",
    "Vowel Mist": "A soft, vocal pad whose vowels drift slowly; play slow chord changes.",
    "Table Organ": "A steady, organ-like tone with a swirling stereo spin: for comping chords.",
    "Sync Brass": "A brassy, biting synth stab that blares on hard notes and stays mellow on soft ones.",
    "Kink Bass": "A bent saw that snaps open and closes fast: a round, plucky bass.",
    "Phase Brass": "Two saws 8 cents apart whose bend swells in, then settles: brass.",
    "Reso Sweep": "A resonant wave whose peak climbs slowly: a filter sweep with no filter.",
    "Alternate Keys": "Square and double sine on alternate cycles: hollow, organ-ish keys.",
    "Ring Bell": "A resonant wave ring-modulated by a saw an octave up: a metallic bell.",
    "Bent Lead": "A saw-pulse wave whose bend swells in after each note starts, mono with a short glide and a light vibrato.",
    "Reso Pluck": "A resonant wave bent hard and let go at once: a hollow, ringing pluck that brightens as you play harder.",
    "Phase Strings": "Two detuned saws whose bend opens slowly and breathes with LFO 2: a soft, chorused string pad.",
    "Phase Organ": "Two nearly pure lines an octave and a fifth apart with a click of bend on each key: a chorused organ.",
    "Ring Drone": "Two resonant lines a fifth apart, ring-modulated, their bend and ring moved by slow LFOs: hold notes and let it turn.",
    "Compass Pad": "Saw, vowel, organ and a glassy edge, circled once every 8 seconds.",
    "Vowel Drift": "Three vowels and a reed blended along a figure of eight: one voice changing.",
    "Sweep Bass": "A saw that sweeps down to a round sine on every note: bright attack, deep body.",
    "Spinning Glass": "Four bright waves walked round the diamond twice a second: a rhythmic shimmer.",
    "Wander Keys": "Square, organ, reed and a vowel on a random road, with a light vibrato.",
    "Compass Lead": "Each note starts on a reed and settles toward saw and square while LFO 1 sways it side to side: a mono lead.",
    "Dust Storm": "Noise, two vowels and a sine on a slow random road through a resonant filter: a gusty texture for held notes.",
    "Diamond Bass": "Saw, square, pulse and organ circled fast under a squelchy filter that snaps open on each note; overlap notes to slide.",
    "Tilt Organ": "Organ, sine and triangle rocked from side to side over a second and a half: a moving, chorused organ.",
    "Compass Brass": "A bright edge falling to saw once per note while the filter swells: a soft brass section; play harder to open it.",
    "Concert Grand": "The reference grand: soft notes round, hard ones bright, a halo of open strings.",
    "Bright Grand": "Harder hammers and an open lid: a pop and rock piano that cuts through.",
    "Upright": "A home upright: stiffer strings, a smaller body, shorter notes.",
    "Felt Piano": "Soft felt and a closed lid: the quiet, intimate piano, with a big pedal halo.",
    "Honky Keys": "An upright with its strings 14 cents apart: the saloon honky-tonk.",
    "Mist Piano": "A soft grand far back in a big room, its open strings and echoes ringing on: for slow, quiet playing.",
    "Tack Piano": "An upright with hard hammers, stiff, slightly sour strings and short notes: bright and percussive.",
    "Wire Bells": "The stiffest strings struck hard an octave up: piano notes that ring like bells, with echoes.",
    "Rising Keys": "A grand with a slow attack that hides the hammer, so chords swell in; chorused, in a big room.",
    "Grand Bass": "The grand's low strings with a strong body and fast dampers: a piano bass line.",
    "Funk Clav": "The bright upper pickup with a little felt and a firm key-up thump; press harder to bend it sharp.",
    "Auto Wah Clav": "The round pickup through a wah that opens on every note; the wheel is the pedal.",
    "Muted Snap": "The felt strip down and the soft tone switch: short, woody plucks.",
    "Clav Bass": "One voice on the round pickup with a shorter ring, for clipped basslines.",
    "Thin Clav": "Both pickups out of phase and pushed a little: the hollow, cutting rhythm sound.",
    "Wah Lead": "The lower pickup driven, one note at a time, with LFO 1 rocking the wah: a talking lead.",
    "Fuzz Snap": "Both pickups, bright and struck hard, pushed all the way into the amp: a gritty rock clav.",
    "Open Ring": "Soft tone, no felt and a long ring: a dark, harp-like keyboard for arpeggios under the pedal.",
    "Felt Tap": "Fully muted and struck hard, with a loud knock on key-up: a dry, echoed tick for rhythm parts.",
    "Step Wah": "The hollow pickups with the wah jumping to a new place every sixteenth: a stuttering funk rhythm.",
    "Concert Harpsichord": "Both 8' choirs and the 4', staggered and a little apart, with the case ringing: the full instrument.",
    "Single Eight": "One 8' choir and a clear jack tock: the clean continuo sound.",
    "Lute Stop": "One 8' plucked near the end of the string: thin, nasal and buzzy.",
    "Buff Pizzicato": "Both 8' choirs muted by felt: a short, dry pluck.",
    "Sixties Pop": "An 8' and a 4' with a hard quill, wide apart and chorused: the pop-record harpsichord.",
    "Little Spinet": "The 4' alone played an octave down, with a small case: a thin, bright little harpsichord.",
    "Wide Shimmer": "All three registers far apart and ringing long, chorused and echoed: a shimmering wash for slow chords.",
    "Continuo Bass": "Both 8' choirs nearly in tune with a soft quill and a big case: a full harpsichord bass line.",
    "Quill Scratch": "A hard quill on half-buffed strings, all scratch and knock: short, percussive notes for rhythm.",
    "Soft Leather": "Leather plectra that answer the touch: soft notes dark and quiet, hard ones bright and loud.",
    "Ballad Vibes": "Soft yarn mallets, the tubes up and the motor turning: the warm, pulsing jazz-ballad vibraphone.",
    "Dry Vibes": "Harder mallets, the motor off and a quick damper: the dry bebop sound.",
    "Slow Motor": "A slow, deep motor with each note pulsing at its own speed, and a long ring.",
    "Glockenspiel": "Steel bars and hard mallets an octave up: bright, bell-like and sparkling.",
    "Celesta Box": "Steel bars with soft mallets, few overtones and a short ring: a music box.",
    "Halo Bars": "Soft mallets under a slow attack and a long ring, the motor turning: vibes that bloom like a pad.",
    "Hollow Bars": "Hard mallets on the middle of the bars with little tube and no motor: hollow, knocking tones.",
    "Fast Tremolo": "The motor at full speed and depth with every note in step: a fast, pulsing tremolo.",
    "Low Bars": "Low bars with soft mallets, the tubes up and a short ring: a round mallet bass.",
    "Ice Drops": "Steel bars struck hard an octave up, each note thrown to a random place and echoed.",
    "Concert Flute": "A focused flute played legato, with a breath vibrato from LFO 1 and aftertouch on Breath.",
    "Low Clarinet": "The clarinet an octave down, blown firmly: hollow and woody, with odd harmonics.",
    "Pan Pipes": "A stopped pipe blown anew on every note: a strong chiff, breath noise and a big room.",
    "Shakuhachi Air": "A breathy flute an octave down, slow to speak, with lots of air; the wheel overblows it.",
    "Breath Pad": "Flutes in chords that swell in and fade out slowly, airy and chorused.",
    "Jazz Flute": "A flute blown hard and breathy, with vibrato; press harder (aftertouch) to push it toward overblowing.",
    "Clarinet Choir": "Clarinets in chords, blown in softly and chorused: a woodwind section for slow harmony.",
    "Woody Bass": "A low clarinet with a stiff reed and a dark bore, tongued hard: a woody, reedy bass line.",
    "Chiff Pipes": "Pan pipes tongued as hard as they go, short and echoed: puffs of pitched air for short notes.",
    "Bottle Blow": "A pipe blown too softly, so the tone comes and goes in the air with slow LFOs: hold long notes.",
    "Solo Violin": "A violin played legato near the bridge, with a small vibrato and aftertouch digging the bow in.",
    "Cello": "The cello body, a warmer string and a slower bow; the wheel swells the bow speed.",
    "Pizz Bass": "The bass body with the shortest bow and a hard bite: a short stroke that rings on like a pizzicato.",
    "Ponticello": "A heavy bow right at the bridge: glassy, thin and full of high harmonics.",
    "Muted Violin": "Con sordino: a light bow over the fingerboard through a lower, darker body.",
    "String Quartet": "Viola bodies in chords, bowed in and lifted slowly with a little rosin, in a room.",
    "Tremolo Bows": "Viola bodies in chords, the bow shaking ten times a second: a nervous string tremolo.",
    "Arco Bass": "A bowed double bass, mono, with a quick bow-in and a bite on hard notes.",
    "Flautando": "A light, slow bow over the fingerboard: airy, soft chords. The wheel swells the bow speed.",
    "Col Legno": "The bow tapped on the string near the bridge: a dry knock with a short ring.",
    "Grit Drone": "A heavy, rosiny bow at the bridge that slowly wanders and swells, the open strings ringing along. Hold one or two notes.",
    "Bongo Ping": "A pinged gate on a lightly folded tone, the modulator a fifth up: each hit opens it as far as it is struck.",
    "Folded Bass": "A mono bass held open, folded and tilted for even harmonics over a modulator an octave down.",
    "Clang Bell": "Deep FM from a modulator at seven times the note and a little sharp, pinged with a long decay.",
    "Growl Lead": "A legato lead whose modulator churns the fold while LFO 1 sweeps it slowly.",
    "Wood Drone": "A slow swell of soft folds over a beating modulator an octave down, in a long reverb.",
    "Vactrol Pluck": "A soft triangle pluck: the gate closes only the tone while the part's envelope lets each note fall away.",
    "Folded Pad": "A slow pad held open, folds breathing in and out over a beating modulator, through the chorus.",
    "Ping Bass": "A pinged mono bass: each note strikes the gate as hard as it is played, so accents bite.",
    "Tin Drum": "A short, tinny metal hit from deep FM at seven times the note and a resonant gate that snaps shut.",
    "Static Garden": "A restless held texture: a square modulator two octaves down chops and folds the tone while its tuning jumps every sixteenth.",
    "Hard Sync Lead": "The classic sync lead: the peak tears down on the first note of each phrase, legato with glide and a touch of drive.",
    "Rip Bass": "A mono bass that rips down an octave and a half on every note, harder with velocity, over a sub square.",
    "Rising Sync": "A pulse whose peak dips at the start of each note and climbs back into it.",
    "Brass Stab": "Poly stabs with a short rip and the master mixed in for body.",
    "Ring Mod Bell": "A triangle synced a twelfth up and ring-modulated by the master: a metallic bell.",
    "Slow Tear": "A pad whose sync peak rises over two seconds and sinks back over three, slowly drifting.",
    "Zap Pluck": "A narrow pulse ripped down three octaves in 80 ms: a zapping pluck for arpeggios.",
    "Bite Keys": "Keys that stay round when played softly and rip open when hit hard.",
    "Random Rip": "A held note whose sync jumps somewhere new every sixteenth: a chattering, stepped timbre over a steady pitch.",
    "Torn Lead": "A driven pulse lead with a sub and resonance, legato with glide, a vibrato and a slowly walking sync.",
    "Glass Cloud": "Long glass grains, lightly sprayed and detuned and panned wide: a shimmering pad.",
    "Choir Drift": "The choir source scanned slowly while LFO 1 walks the vowels, in a long reverb.",
    "Bell Dust": "Sparse, short bell grains at random times and places, some an octave off, through a delay.",
    "Morph Pad": "Env 1 carries each chord's grains from Morph's sine towards its saw.",
    "Air Texture": "Tiny, dense, irregular grains of breath noise, half of them backwards.",
    "Formant Voice": "Synchronous grains of the choir: a buzzy singing lead whose vowels LFO 1 walks across notes.",
    "Grain Bass": "Synchronous grains of the pulse source as a mono bass, the formant kicked up at the start of each note.",
    "Dusty Organ": "An organ remade from dense, smooth grains, a little sprayed and detuned: worn and warm.",
    "Frozen Strings": "Long, swelling string grains, some backwards, scanning slowly: chords that hang in the air.",
    "Tape Stutter": "Eight long choir grains a second in strict time, half of them backwards: a stuttering tape loop.",
    "Octave Halo": "Organ grains sprayed wide and detuned, most of them an octave up or down: a slow, shimmering halo.",
    "Square Lead": "The chip lead: a 25 % pulse doubled 8 cents up, mono, with a light vibrato.",
    "Triangle Bass": "The stepped 4-bit triangle, crushed to 4 bits: a gritty, round bass.",
    "Tracker Chord": "One key plays a major chord as a 50 Hz arpeggio on a thin 12.5 % pulse.",
    "Sync Sweep": "A synced saw that Env 1 tears open at the start of every note.",
    "Laser Coin": "A square that drops two octaves into each note in 80 ms, held at 11 kHz.",
    "Bit Bells": "A square ring-modulated a twelfth up: clangy chip bells that ring out.",
    "Pulse Pad": "A free pulse whose width LFO 1 sweeps, doubled 12 cents up and swelling in: a chip pad.",
    "Bit Bass": "A crunchy saw bass at 6 bits and 16 kHz, each note dropping a fifth into pitch; slides glide.",
    "Zap Toms": "The stepped triangle dropping an octave and a half into each hit: chip toms.",
    "Power Up": "A 25 % pulse that climbs two octaves into each note while flipping to its octave: a power-up jingle.",
    "Count In": "Cycle from One with a Count of 4: four notes say one, two, three, four, each sung on its note.",
    "Robot Hello": "A flat, monotone hello on every note from an impulse buzz on 6 bits.",
    "Ooh Machine": "A looping ooh on a saw buzz with breath, swelling into chords: a choir of robots.",
    "Speak Keys": "Key mode: every key of the octave speaks its own word, short and dry at 8 kHz.",
    "Morph Scrub": "Morph slowed to a quarter and looped while LFO 1 scrubs where it starts.",
    "Big Voice": "A giant saying no on every note: big, dark formants on a saw buzz, mono.",
    "Yeah Lead": "Yeah as a legato lead on a crunchy impulse buzz, with a vibrato and an echo.",
    "Hush Choir": "A whispered ah looping in chords: all breath, a small bright voice.",
    "Beat Talk": "Key mode spoken fast and cut short at 6 kHz and 6 bits: every key a talking drum.",
    "Go Stop": "Cycle mode with a Count of 2: go, stop, go, stop, sung slowly with a big contour.",
    "Theremin": "The theremin: a legato hand that swoops and overshoots each leap, and a vibrato that grows in after half a second. The wheel widens it.",
    "Space Signal": "The 1950s flying saucer: a warm, thick theremin with a wide, fast vibrato through dripping springs.",
    "Ondes Palm": "The ondes' sine with its octave stop, through twelve strings that ring along with the notes you play.",
    "Gong Ondes": "The hollow stop through a metal gong that rings on at its own fixed pitches after each note.",
    "Nasal Ondes": "The thin, reedy nasal stop with a body at 1.4 kHz; press harder to swell it.",
    "Hum Bass": "The bowed stop as a warm mono bass: an exact hand and no vibrato.",
    "Ghost Pad": "Airy sine chords with the octave stop, each note scooping up, through the springs and the chorus.",
    "Night Whistle": "A breathy whistle an octave up: a loose hand swoops far into each note, with a slow vibrato in a long room.",
    "Spring Pluck": "The bowed stop plucked short into the springs, which ring on after each note.",
    "Singing Saw": "A pure, wavering sine that slides between notes with an early, wide vibrato. Play it legato.",
    "Sitar": "Yaman on C#: a buzzing bridge and a ringing halo of sympathetic strings. Legato with a glide and a Bend range of 5, for meend.",
    "Bright Jawari": "The 1960s pop sitar: all buzz, struck hard near the bridge, short.",
    "Taraf Drone": "A soft buzz into loud, long sympathetic strings on A: they hum on long after each note.",
    "Raga Arp": "Bhairavi on D, plucked in arpeggios, each note muted short.",
    "Dark Surbahar": "The bass sitar: lower, rounder and longer, with a big gourd.",
    "Bloom Strings": "Plucked chords that swell in instead of striking, a soft buzz and a long, loud halo of sympathetic strings.",
    "Dry Wire": "No buzz and no sympathetic strings: a bright, dry wire plucked near the bridge and muted fast.",
    "Slide Sitar": "A buzzing lead in Asavari on A, legato with a long glide, the sympathetic strings answering.",
    "Chikari Strum": "The two drone strings loud on every note, each stroke muted quickly: rhythm strokes.",
    "Marwa Dusk": "Marwa on C: the sympathetic strings ring loud and long on its flat second and sharp fourth, through the delay.",
    "Paris Musette": "Three middle reeds beating at 6 Hz: the bal-musette accordion. The mod wheel is the bellows.",
    "Harmonium": "Soft reeds an octave apart in a wooden box, slow to speak, the bellows turning every 2.5 s.",
    "Blues Harp": "A harmonica in C: your velocity and pressure are the breath, and hard draw notes bend flat.",
    "Tango Reeds": "Dry reeds an octave apart, quick and bright, for tango and comping.",
    "Reed Bass": "The low reed at pitch with the middle reed above it: a mono accordion bass.",
    "Musette Waltz": "Stradella bass and chord buttons below C5, a musette melody above, the bellows turning every two bars.",
    "Drone Box": "Worn harmonium reeds an octave apart, the bellows pumped slowly by hand: hold one or two notes as a drone.",
    "Grand Bellows": "Every reed on and a gentle bellows shake: a wide, slow-speaking reed pad for held chords.",
    "Piccolo Reed": "The high reed alone with a light vibrato, played an octave down so it sounds at the key: a thin, whistling legato lead.",
    "Cupped Hands": "A harmonica played as chords, the hands fluttering over it; play harder for more breath.",
    "Busker": "An old street accordion, bright, quick and a little out of tune: for short, punchy chords.",
    "Shoreline": "Long, slightly uneven waves that sing the note at every crest. Hold a chord and let it breathe.",
    "Night Swell": "Short waves on a major triad per note; every note of a chord breaks on its own.",
    "Spray Lead": "Each note starts at the crest of a short, steep wave and throws spray: an airy mono lead.",
    "Breaker Bass": "Root and octave hitting at the crest of a short wave, silent between: a breathy bass.",
    "Spindrift": "Spray off a breaking wave with only a hint of pitch: short splashes to play as percussion.",
    "Sea Hum": "Gentle, steady surf with the root and its octave humming faintly inside it: a calm sea to hold under a melody.",
    "Storm Surge": "Steep, uneven breakers crashing in a roar of foam, the backwash dragging the pitch down. Play low notes.",
    "Riptide": "Each note starts in the backwash, its pitch sinking as the water pulls back: a sliding mono lead.",
    "Deep Current": "Long, dark waves on root and fifth, each note rolling in on its own: a slow, rumbling pad.",
    "Fiddlehead": "An arch that grows six levels of finer detail over three seconds: one note uncurling like a fern.",
    "Koch Organ": "A zigzag drawn from four copies of itself: a bright, reedy organ with a jagged top.",
    "Endless Frond": "Copies of the arch stacked an octave apart and sliding upward for ever under a slow saw: a rising drone that never arrives.",
    "Bramble Lead": "A rough, twisted Leaf for a mono lead: play harder for a fizzier top.",
    "Ratio Bells": "Copies 2.76 times apart, decaying: inharmonic bells from one simple shape.",
    "Frond Bass": "A ramp's harmonics copied an octave apart, the top softened: a full, buzzy mono bass.",
    "Stair Keys": "A Leaf drawn from steps on two branches, decaying: soft, woody keys; play harder for a rougher tone.",
    "Moss Pad": "Copies a twelfth apart, half twisted, the twist drifting slowly: a soft, hollow pad.",
    "Spore Pluck": "A zigzag Leaf whose roughness snaps shut after the attack: a bright, clicky pluck for sequences.",
    "Thicket": "Copies packed close together, eight levels deep, slowly zooming: a dense, glinting cluster to hold.",
    "Clockwork": "Every note of a chord ticks at its own rate, five accents in eight: chords become interlocking clockwork.",
    "Phase Drift": "A held fifth ticks three against two in ringing pings, drifting slowly in and out of step.",
    "Rhythm to Tone": "Each note starts as a slow rhythm and speeds up into a tone within half a second.",
    "Gear Bass": "Chirps at the note's own pitch, three accents in eight: a bass with a sub-harmonic growl.",
    "Tick Arp": "Swung noise ticks, seven in sixteen, each note counting from its own start.",
    "Ratchet Roll": "Noise ticks three octaves below the note, fading: every low note becomes a drum roll, faster as you play higher.",
    "Telegraph": "Short beeps an octave up in a five-in-eight pattern: a mono lead that taps out code.",
    "Hailstones": "Ringing pings at random times around every note of a chord: a glittering, restless pad.",
    "Escapement": "Long bell pings two octaves up, three in seven, locked in step: a slow clockwork music box.",
    "Zipper Bass": "Clicks two octaves below the note in a two-in-three pattern: a buzzing, stuttering mono bass that glides.",
    "Ping Pong": "A ping-pong ball on a wooden block for every note, bouncing faster and softer; harder notes drop it from higher.",
    "Marble Drop": "Three marbles on a glass plate, dropped from slightly different heights, their bounces interleaving.",
    "Steel Rain": "Eight balls scattered over a metal plate: a shower of pings over each chord that thins out.",
    "Tom Rebound": "A stick rebounding off a drum skin a few times, caught when you lift the key.",
    "Superball": "A superball on glass: high, lively bounces that take seconds to settle.",
    "Loose Change": "A handful of coins spilled on a metal tray, each landing differently.",
    "Hand Patter": "Two fingers on a drum skin with a quick grace bounce: hand drums; play harder for a brighter slap.",
    "Icicle Keys": "A bead dropped on glass from just above it: one strike and a grace note, ringing on.",
    "Moon Bounce": "Two balls on a wooden floor in moon gravity: slow, floating bounces that take seconds to settle.",
    "Popcorn": "Six kernels on a hot wooden pan in heavy gravity: a crackle of short pops on every note.",
    "Sierpinski": "Rule 90 from one cell on a ladder of whole tones: a held note draws a Sierpinski triangle.",
    "Rule 30 Organ": "Rule 30's chaos on the harmonics, seeded by each key: an organ whose chord of partials never repeats.",
    "Traffic": "Rule 184's traffic: cars of partials sliding up a ladder of whole tones, from a scattered start.",
    "Glider Bass": "Rule 110 on sixteen odd harmonics: a hollow mono bass whose top crawls with gliders.",
    "Mutant Haze": "Rule 22 with mutations, fast, every cell trailing for two seconds: a shimmering granular cloud.",
    "Cell Bells": "Rule 150 from one cell on a ladder of fifths, every cell ringing on: bells that grow as they fade.",
    "Rule 54 Lead": "Rule 54 on twelve harmonics, seeded by the key: a gliding mono lead whose colour flickers.",
    "Cluster Cells": "Rule 45 on a ladder of quarter tones, slow and blurred: a cluster pad that keeps shifting.",
    "Blip Grid": "Rule 90 on odd harmonics, a new row every sixteenth at 120 BPM: crisp, rhythmic blips.",
    "Bit Storm": "Rule 30 with mutations, forty rows a second over 32 semitones: a storm of sparks on every hit.",
    "Tight Drum": "A small taut skin struck near the rim, harder hits brighter and starting sharp, like a tom.",
    "Talking Skin": "A rubbed skin as a mono bass; the mod wheel and a slow LFO move where it is heard from, so it talks.",
    "Sheet Metal": "A stiff, warped steel strip hit hard: clangy, inharmonic and long.",
    "Glass Plate": "A glass plate rubbed with a soft cloth: a slow, shimmering drone.",
    "Mallet Mesh": "A soft mallet on a small stiff plate: a woody, marimba-like voice for chords.",
    "Oil Drum": "A stiff, warped steel plate struck with a rubber stick: a ringing, tuned drum for melodies.",
    "Skin Kit": "Oblong skins under the drum keys, starting sharp and settling: a kit of hand-tuned drums.",
    "Brushed Steel": "A long steel strip rubbed hard, the listening point wandering: a grinding, singing metal drone.",
    "Block Tones": "The smallest plate struck hard in the middle, its highs dying at once: dry, pitched wood blocks.",
    "Thump Bass": "A slack skin thumped in the middle, dropping in pitch: a round mono bass; play harder for more attack.",
    "Open Strings": "Plucked strings that ring each other: a harp-like chord blooming on its shared harmonics as it holds.",
    "Tanpura": "A bowed drone through a buzzing bridge, swelling as its notes feed each other.",
    "Pedal Down": "A felt piano with the pedal held: struck, slightly stiff strings ringing each other.",
    "Rub": "Wide reach and full coupling: clusters rasp and beat, fifths bloom.",
    "Steel Bass": "A clean, stiff struck bass with eight partials, played mono so nothing couples.",
    "Halo Strings": "A bowed string pad whose held chords ring each other; push the wheel up and they swell and bloom on their shared harmonics.",
    "Iron Chimes": "Hard-struck, very stiff strings: bright, slightly clanging chimes that ring on under the sustain pedal.",
    "Snap Wire": "A bright, short pluck that stops dead when you let go; play harder for more bite.",
    "Rosin": "A bowed solo string with a little bridge buzz and a gentle vibrato; play it legato and it slides.",
    "Bridge Buzz": "Ringing plucked strings through a fully buzzing bridge: every note rasps and its neighbours answer. Bend range 5 for slides.",
    "Monsoon": "A full, warm downpour on the chord's harmonics, with wind and a distant rumble.",
    "Howl": "A sharp, whistling wind lead that bends with the gusts; the wheel stirs it up.",
    "Tin Roof": "Rain only: a quick patter of drops on each note's first three harmonics, plucky and in tune.",
    "Far Front": "Thunder rolling under a soft, dark wind with a few drops: a distant storm as a drone.",
    "Gale Bass": "A mono bass of whistling wind and thunder, with drops only on the root: it growls and breathes.",
    "Hail Shower": "A burst of tiny, high drops on each note, like hail on a window; harder notes hail harder.",
    "Drizzle": "Slow, long-ringing drops on each note and its octave: soft keys that drip and fade.",
    "Twister": "A whistling wind bending wide in quick gusts and sweeping from side to side: hold a note for a storm drone.",
    "Thunderclap": "Rain on a quiet storm; play hard and the thunder strikes at once under the note.",
    "Rising Storm": "A light shower on the chord: push the wheel up and it builds into a full storm, then eases back.",
    "Old Cassette": "Saw keys on a worn cassette: they warm, wobble and gather hiss as you hold, then settle.",
    "Melting Lead": "A triangle lead that sags and wobbles as it holds, and dies with a tape stop on release.",
    "Dub Plate": "A square bass pushed into the tape: saturated and thick, kept young by Fresh.",
    "Burial": "A saw drone left to rot: the treble fades, holes and hiss creep in, and the pitch drifts.",
    "Tape Bells": "Sine bells on a tape that crumbles under every note: dropouts and print-through.",
    "Warped Pad": "Saw chords on a stretched tape, dulled soft: a pad with a slow, seasick wow.",
    "Reel Pluck": "A saw on a tape that wears out in half a second: each note dulls and saturates as it plucks.",
    "Worn Sub": "A sine bass that saturates into a growl as it holds; harder notes drive harder, and legato notes glide.",
    "Power Cut": "A square hit whose tape grinds to a halt each time you let go: the pitch falls away.",
    "Thrift Organ": "A square organ on a cheap tape deck: fast flutter and a little hiss, kept young by Fresh.",
    "Gathering": "Eight saws a note that start as a noisy cluster and gather into one tone in a third of a second.",
    "Fireflies": "Sixteen sines two octaves wide, starting in step, blooming apart, then gathering into one: a drone.",
    "Restless": "Six saws that pull at each other but never lock: a beating, breathing cluster.",
    "Snap Lead": "Five pulses that snap together in 80 ms, glide as one, and drift apart on release.",
    "Huddle Bass": "Four saws: a wide, detuned attack that tightens into one clean bass note.",
    "Slow Accord": "Twelve triangles a note, close together, that take seconds to agree: a pad that settles as it holds.",
    "Quick Lock": "Three sines that start in step and lock at once: a short pluck with a bright first beat.",
    "Scatter": "Saws that lock on each short note and fly apart as it rings out: play staccato.",
    "Push Pull": "Six pulses whose pull rises and falls: hold a note and they lock, break apart and lock again.",
    "Crowd Brass": "Sixteen saws in a tight crowd with a brassy bite on each chord.",
    "Glass Shatter": "A folded sine cut into 15 ms shards that stutter and run backwards: a skittering arp.",
    "Broken Lead": "A saw-square lead that repeats and reverses its shards, at 10 bits.",
    "Chip Choir": "Pulses at 6 bits and 8 kHz with the crush locked to each note: crunchy chords that stay in tune.",
    "Skip Bass": "A synced saw that skips shards and drops out: a bass that trips over itself.",
    "Data Rain": "A 2-second folded buffer with every glitch at 0.2, each side its own: data falling in the reverb.",
    "Glitch Drums": "Tiny pulse shards, stuttered, gapped and crushed: a pitched glitch kit on any keys.",
    "Rewind Pad": "Long, smooth folded shards that often run backwards: a pad on rewind.",
    "Stutter Lead": "A synced lead that breaks into stutters the longer you hold a note.",
    "Crunch Keys": "A saw-square at 4 bits with the crush locked to each key: gritty keys that stay in tune.",
    "Dead Pixel": "Long pulse shards that skip and black out, their timbre jumping at random: hold a note for a broken signal.",
    "Cave Drip": "One tuned drip at a time, falling into a deep pool in a cave.",
    "Brook": "A babbling stream of drops on the chord's notes and fifths.",
    "Plink Keys": "One liquid plink a note, rising into pitch.",
    "Bubble Bass": "A gurgling, round bass over a deep pool.",
    "Kettle": "A rolling boil of drops on the chord's harmonics.",
    "Water Drum": "One heavy drop a note into a full pool, with a splash: a tuned water drum.",
    "Dew Keys": "One clear, long-ringing drop a note that barely rises: soft, glassy keys.",
    "Faucet": "A steady drip ten times a second on the note and its octaves: a dripping lead.",
    "Sonar Ping": "A slow ping a second that sweeps all the way up and echoes far.",
    "Rain Garden": "Random drops scattered over each note's harmonics: hold a chord for a garden in the rain.",
    "Breath Flute": "Odd harmonics in a light haze with a chiff that settles; harder notes are breathier.",
    "Fog Pad": "Twenty-four hazy harmonics, wide and slow: a pad made of fog.",
    "Spotlight": "A clear harmonic walking up and down through the fog.",
    "Tide": "Thirty-two harmonics washing from tone into wind and back.",
    "Steam Bass": "Six dark harmonics with a burst of steam at each note.",
    "Mist Organ": "Twelve nearly pure harmonics with a faint flutter: an airy organ.",
    "Whisper Choir": "Breathy harmonics with a spotlight that drifts like a vowel: a whispering choir.",
    "Air Pluck": "Harmonics that are almost all breath, cut short: a soft, airy pluck.",
    "Static Bloom": "Thirty-two clear harmonics that dissolve into static as you push the wheel up.",
    "Ghost Whistle": "Three dark, breathy harmonics with vibrato that glide from note to note: a ghostly whistle.",
    "Prime Bells": "Twenty prime-numbered partials that ring and die, the high ones first: clear, slightly hollow bells.",
    "Golden Gong": "Thirty-two partials on powers of the golden ratio: a gong that blooms and fades.",
    "Root Drone": "Square-root partials: a cluster that thickens as it rises, beating between the sides.",
    "Fibonacci Pad": "Fibonacci partials folded into two octaves: a soft cluster around the fifth and sixth.",
    "Series Morph": "An organ that slowly turns into a gong and back.",
    "Odd Bass": "A few prime partials that die fast, the high ones first: a woody, hollow bass. Play it short.",
    "Bronze Keys": "Golden-ratio partials struck like metal bars; play harder for a brighter ring.",
    "Glint Lead": "Each note starts bent toward the primes and settles into a clear, shimmering tone; slides between legato notes.",
    "Stepped Chimes": "Golden partials that jump toward the primes and back at random, twice a second: hold a note and let it shift.",
    "Prime Blocks": "Four prime partials gone in a moment: a dry, tuned wood block for rhythms.",
    "Orbit Pad": "Three strands on octaves turning slowly, each chord note fanned to its own angle: a pad that circles the room.",
    "Binaural Drone": "One sine whose ears sit 4 Hz apart: a binaural beat that stays alive in mono.",
    "Helix Lead": "Two saws in unison turning opposite ways: a legato lead that twists between the ears.",
    "Pendulum": "Two triangle strands swinging to the far side and back: a pad that rocks left and right.",
    "Spiral Stair": "Six odd-harmonic strands, each turning twice as fast as the last: arpeggios that spiral upward.",
    "Turning Bass": "Triangles on the note and the octave, turning slowly between the ears, still solid in mono.",
    "Spin Pluck": "Four sine strands spinning fast: a pluck that flickers between the ears, each note fanned to its own angle.",
    "Sway Pad": "Odd harmonics swinging out and back, every other one the other way: a slow pad that rocks side to side.",
    "Rotor Organ": "Six sine drawbars turning fast against each other: an organ heard through a spinning speaker.",
    "Vortex": "Three saws whose spin speeds up into a roar and slows again; legato notes slide into each other.",
    "Hold Note": "The classic: hold a note and the octave swells out of it and sings.",
    "Fifth Wail": "A pushed amp where held notes wail on the fifth above the octave, wavering.",
    "Amp Wall": "Chords into a loud amp: each note blooms on the harmonic the room favours.",
    "Clean Swell": "A clean string that slowly swells back on its own fundamental.",
    "Walk Up": "The player walks toward the amp and back: the bloom steps between harmonics.",
    "Fuzz Bass": "A thick string into a hot, dark amp with no feedback: a fuzz bass for short notes.",
    "Clean Funk": "A clean, bright string picked near the bridge and muted fast: scratchy rhythm parts.",
    "High Scream": "Driven hard, two octaves up screams in fast and wavers. Hold a note and bend it.",
    "Overtone Wash": "Chords left ringing far from the amp, a high overtone rising slowly over each one.",
    "Crunch Stabs": "Short, crunchy chords, choked as soon as the keys come up.",
    "Pure Choir": "A soft choir whose chords settle into pure ratios from their root.",
    "Still Organ": "An organ without the beating: every chord goes still at once.",
    "Slow Settle": "Each chord slides audibly into tune from its lowest note.",
    "Blue Seventh": "Barbershop sevenths in 7-limit ratios.",
    "Fifths Drone": "Static just intonation in A: every note tuned from the tonic.",
    "Pure Strings": "Dark saws that the mod wheel opens up, chords settling into tune as they swell.",
    "Clear Keys": "A triangle that rings and fades, already in tune; harder notes are brighter.",
    "Calm Brass": "Saws with a filter that blooms on each chord, sevenths tuned to 7/4.",
    "Temper Sway": "The tuning swings slowly between equal temperament and pure: hold a chord and hear the beating come and go.",
    "Warm Ratios": "Warm, nearly sine voices tuned from C with 7-limit ratios: a still pad for one key.",
    "Summer Field": "Eight cicadas a note, swelling out of step: a summer field.",
    "Night Cricket": "A cricket scraping its file four times a second, each stroke a chirp.",
    "Tick Tock": "Ticking that follows the notes; harder notes snap more.",
    "Rattle Bass": "A rattling buzz bass from fast five-rib buckles.",
    "Cicada Choir": "Slow calls from four callers a note, swelling into the hall.",
    "Seed Pod": "One click into a ringing body: a tuned, hollow knock. Play rhythms.",
    "Hornet Lead": "A tight buzz with a vibrato that slides between legato notes: an insect that sings the tune.",
    "Meadow Night": "Six scraping crickets a note, fast and ragged, spread wide: hold a note for a meadow after dark.",
    "Wing Organ": "The membrane buzzing almost at the note, never resting: a reedy organ for chords.",
    "Chirp Pulse": "Calls a quarter of a second long with rests between: held chords pulse in quick chirps.",
    "Morning Field": "Five drifting saws in octaves and fifths, slow to rise: a soft drone.",
    "Cluster Hum": "Five oscillators a few cents apart: a slow, rolling beat.",
    "Copper Sky": "Cross-modulated, band-passed, resonant and driven: the focused drone.",
    "Shortwave": "Streams of random beeps from the clocked chaos box.",
    "Low Siren": "A slow siren wailing under a resonant filter.",
    "Sun Lead": "The melodic pair a few cents apart, gliding, through a singing filter.",
    "Grit Bass": "Two oscillators an octave apart, driven through a buzzing filter that snaps on each note: a mono bass.",
    "Dusk Chord": "Five squares on a minor seventh chord from one key, a band-pass sweeping slowly through them.",
    "Static Ticks": "The chaos box clocked fast, chopped and random, cut short: ticking static.",
    "Wire Lead": "Two oscillators a fifth apart bending each other through a band-pass, with a vibrato; legato notes glide.",
    "Flare Pluck": "A resonant filter snapping shut on every note: a mono pluck for arpeggios.",
    "Concert Stage": "The concert grand from the bench, lid open: the reference piano.",
    "Recital Hall": "The concert grand heard from the hall, with more of its strings ringing together.",
    "Studio Close": "Mics inside the lid on a brighter hammer, with a little of the action: a pop and jazz piano.",
    "Parlour Grand": "A smaller grand with the lid half up and a little key-to-key unevenness.",
    "Home Upright": "An upright at home: lid shut, a slightly worn action you can hear.",
    "Felt Night": "The upright with the felt strip down: soft, close and intimate, with its noises.",
    "Saloon Upright": "An upright with its strings out of tune with each other, hard felt and a worn action: the bar-room piano.",
    "Thunder Grand": "The concert grand struck hard in the bass, with all its knock and ring.",
    "Far Hall": "From the back of the hall, lid half up, soft felt: a distant grand that blooms under the pedal.",
    "Even Grand": "A perfect machine: every string in tune, no stretch, no unevenness, ringing long and pure.",
    "Club Parlour": "The parlour grand miked close, lid down, quick dampers: short, dry comping.",
    "Walnut Bass": "Three saws, one an octave down, driven into the ladder: the fat mono bass.",
    "Thumb Funk": "A square and a narrow pulse with a snappy contour and a little glide: a mono funk bass.",
    "Singing Lead": "High Emphasis and full keytracking: a legato lead that whistles as it glides.",
    "Brass Section": "Three detuned saws with a slow filter attack, played as chords.",
    "Breathing Poly": "A triangle and a shark tooth with a slow filter and Age at 0.7: a soft pad whose voices drift apart.",
    "Overdriven Organ": "Squares on the note, the octave and the twelfth, the mixer driven hard: a gritty organ.",
    "Round Sub": "Triangles on the note and an octave down, the filter nearly shut: a round, deep sub that fades on its own.",
    "Poly Pluck": "Two saws a hair apart, the filter snapping shut on each note: a pluck for chords and arpeggios.",
    "Ladder Ping": "The filter on the edge of singing, pinged on each note: tuned drops of resonance. Velocity matters.",
    "Old Strings": "Two saws and a pulse on tired cards, slow to rise, with a gentle vibrato: an old string machine.",
    "Parallel Fifths": "Saws on the note, the fifth above and the octave below, gliding: a mono lead that plays in fifths.",
    "Tide Pool": "Tiny, uneven waves on root and fifth spread wide: a glittering shimmer for arpeggios.",
    "Noise Kit": "Noise drums split at the closed hat: hiss for the kick, snare and clap, the short metallic loop for the hats and cymbal, each hit dropping into its pitch.",
    "Heartbeat": "A heart drawn again and again while the key is held (Loop).",
    "Star Arp": "Key mode from the heart on: every key in the octave draws a different shape, read quickly.",
    "Pixel Rain": "A fast, shimmering checkerboard in a long reverb: glittery rain.",
    "Love Letter": "Spell mode on LOVE: each note writes the next letter, softly blurred and chorused. Play legato.",
    "Moon Rise": "A crescent moon drawn slowly, tall and blurred, over and over while the key is held, in a long hall.",
    "Digit Keys": "Key mode from 0: every key in the octave writes its own digit (C is 0, D is 2, G is 7).",
    "Spiral Loop": "A spiral drawn over and over, low and quick, into a dotted echo.",
    "Drawn Bass": "A slope read at full speed with the rows packed tight: a buzzing mono bass.",
    "Bass + Pad": "A split with a layer: an Analog bass below C4; above it a chorused saw pad and a sine bell an octave up.",
    "Velocity Keys": "A velocity layer: soft notes play sine keys, notes at velocity 90 and up an Analog brass stab.",
}

GROUPS = {"Master": "Master", "FX": "Effects", "Part": "Part", "Mod": "Mod"}


def data():
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "manual.json"
        subprocess.run(["cargo", "run", "--release", "-q", "-p", "synthmorph_demos", "--", "--manual-data", str(path)],
                       cwd=ROOT, check=True, stdout=subprocess.DEVNULL)
        return json.loads(path.read_text())


def esc(s):
    return html.escape(s, quote=False)


def page(title, chapter_tab, body):
    return (f'<section class="page odd">\n'
            f'  <div class="rh"><span><b>Synthmorph</b> Owner\'s Manual</span><span>{title}</span></div>\n'
            f'  {chapter_tab}\n{body}\n  <div class="pn">0</div>\n</section>\n')


def engine_table(e):
    rows = "\n".join(
        f'    <tr><td class="n">{esc(m["name"])}</td><td class="r">{esc(m["min"])} – {esc(m["max"])}<br>({esc(m["default"])})</td>'
        f'<td>{esc(m["blurb"])}</td></tr>' for m in e["macros"])
    return ('  <table class="macros">\n    <tr><th>Knob</th><th>Range (default)</th><th>What it does</th></tr>\n'
            f'{rows}\n  </table>')


def engine_index_pages(engines):
    """The engines in picker order, a row each; always an even number of pages, so
    the engine pages after it keep their spreads."""
    out = []
    for start in range(0, len(engines), ENGINES_PER_PAGE):
        chunk = engines[start:start + ENGINES_PER_PAGE]
        rows = "\n".join(
            f'    <tr><td class="n">{esc(e["name"])}</td><td>{esc(e["blurb"])}</td>'
            f'<td class="r"><span data-ref="engine-{e["id"]}">0</span></td></tr>' for e in chunk)
        cont = "" if start == 0 else " (continued)"
        intro = ("  <p>Every engine, in the order of the Engine card's dropdown, with the page where it is described. "
                 "The same line is the engine's tooltip in the dropdown.</p>\n" if start == 0 else "")
        body = (f'  <h2 class="bar">All the engines{cont}</h2>\n{intro}'
                '  <table class="engines">\n    <tr><th>Engine</th><th>What it is</th><th>Page</th></tr>\n'
                f'{rows}\n  </table>')
        out.append(page("3 · Engines", '<div class="tab t3">Engines</div>', body).replace('class="page odd"', 'class="page even"'))
    if len(out) % 2:
        out.append(page("3 · Engines", '<div class="tab t3">Engines</div>', "  <p class=\"small\">Notes</p>"))
    return "".join(out)


def presets_pages(presets):
    names = {p["name"] for p in presets}
    missing = names - DESCRIPTIONS.keys()
    stale = DESCRIPTIONS.keys() - names
    if missing or stale:
        raise SystemExit(f"preset descriptions: missing {sorted(missing)}, stale {sorted(stale)}")
    out = []
    for start in range(0, len(presets), PRESETS_PER_PAGE):
        chunk = presets[start:start + PRESETS_PER_PAGE]
        rows = []
        for p in chunk:
            engines = " + ".join(p["engines"])
            parts = len(p["engines"])
            kind = f'{parts} parts · {engines}' if parts > 1 else engines
            rows.append(
                f'    <tr><td class="n">{esc(p["name"])}<div class="chain">{esc(kind)}</div></td>'
                f'<td><div class="desc">{esc(DESCRIPTIONS[p["name"]])}</div><div class="small">Sample: the {esc(p["phrase"])} phrase</div></td>'
                f'<td><img src="../media/{p["stem"]}.png" alt=""></td></tr>')
        cont = "" if start == 0 else " (continued)"
        body = (f'  <h2 class="bar">Factory presets{cont}</h2>\n'
                f'  <table class="pre">\n    <tr><th>Preset</th><th>Sound</th><th>Spectrogram</th></tr>\n'
                + "\n".join(rows) + "\n  </table>")
        out.append(page("6 · Presets", '<div class="tab t6">Presets</div>', body))
    return "".join(out)


def params_pages(params):
    rows = []
    for p in params:
        pid = p["id"]
        # one row stands for each family of repeated mod params
        if re.search(r"_env2_|_lfo2_|_mod[2-8]_", pid):
            continue
        pid = pid.replace("_env1_", "_env{1,2}_").replace("_lfo1_", "_lfo{1,2}_").replace("_mod1_", "_mod{1..8}_")
        rng = p["min"] if p["min"] == p["max"] else f'{p["min"]} – {p["max"]}'
        if pid == "fx_order":
            rng = "6 orders"
        rows.append((GROUPS[p["group"]], pid, p["label"], rng, p["default"], p["tip"]))
    out = []
    starts = [0] + list(range(PARAMS_FIRST_PAGE, len(rows), PARAMS_PER_PAGE))
    for start, end in zip(starts, starts[1:] + [len(rows)]):
        chunk = rows[start:end]
        trs = "\n".join(
            f'    <tr><td class="g">{g}</td><td class="r">{esc(i)}</td><td class="n">{esc(l)}</td>'
            f'<td class="r">{esc(r)}</td><td class="r">{esc(d)}</td><td class="t">{esc(t)}</td></tr>'
            for g, i, l, r, d, t in chunk)
        cont = "" if start == 0 else " (continued)"
        body = (f'  <h2 class="bar">Parameter list{cont}</h2>\n'
                + ('  <p class="small">Every parameter a host can automate, by id. Part parameters exist once per part: '
                   '<code>p{n}</code> is <code>p1</code> to <code>p8</code>. The 16 engine knobs of each part are '
                   '<code>p{n}_m1</code> to <code>p{n}_m16</code>; what they do depends on the engine (chapter 3).</p>\n'
                   if start == 0 else "")
                + '  <table class="params">\n    <colgroup><col style="width:17mm"><col style="width:37mm"><col style="width:17mm">'
                  '<col style="width:24mm"><col style="width:22mm"><col></colgroup>\n    <tr><th>Group</th><th>Id</th><th>Name</th><th>Range</th><th>Default</th><th>What it does</th></tr>\n'
                + trs + "\n  </table>")
        out.append(page("Appendix", '<div class="tab t8">Appendix</div>', body))
    return "".join(out)


def perf_pages(engines):
    """Each engine's row of the README's Performance table (its default settings; the
    README's heavier variants, named "Engine, setting", are left out)."""
    section = README.read_text().split("## Performance", 1)[1].split("\n## ", 1)[0]
    rows = {}
    for line in section.splitlines():
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        # "Kit (every voice a cymbal)": the note in brackets says how it was measured
        name, _, how = cells[0].partition(" (")
        if len(cells) == 4 and name and "," not in name and cells[1].isdigit():
            rows[name] = cells[1:] + [how.rstrip(")")]
    names = [e["name"] for e in engines]
    missing = [n for n in names if n not in rows]
    if missing:
        raise SystemExit(f"README performance table: no row for {missing}")
    def how(note):
        return f'<div class="small">{esc(note)}</div>' if note else ""

    out = []
    for start in range(0, len(names), PERF_PER_PAGE):
        chunk = names[start:start + PERF_PER_PAGE]
        trs = "\n".join(
            f'    <tr><td class="n">{esc(n)}{how(rows[n][3])}</td><td class="r">{rows[n][0]} µs</td><td class="r">{rows[n][1]} µs</td>'
            f'<td class="r">{esc(rows[n][2].replace(" (", " µs ("))}</td></tr>' for n in chunk)
        cont = "" if start == 0 else " (continued)"
        intro = ('  <p>Microseconds of CPU per 512-sample block at 48 kHz, on one core of an Apple M2 Pro (median of 1000 blocks; '
                 'real time is 10 667 µs), each engine at its default knobs. From '
                 '<code>cargo test --release -p synth-core --test perf -- --ignored --nocapture</code>; the README also lists '
                 'heavier settings. The three effects together add about 35 µs per block while they play; an effect that is off, '
                 'or hears nothing, costs nothing.</p>\n' if start == 0 else "")
        body = (f'  <h2 class="bar">Performance{cont}</h2>\n{intro}'
                '  <table class="perf">\n    <tr><th>Engine</th><th>1 voice</th><th>8 voices</th><th>8 parts × 16 voices</th></tr>\n'
                f'{trs}\n  </table>')
        out.append(page("Appendix", '<div class="tab t8">Appendix</div>', body))
    out[0] = out[0].replace('<section class="page odd">', '<section class="page odd" data-anchor="perf-table">', 1)
    return "".join(out)


def splice(text, name, content):
    pat = re.compile(rf"(<!-- BEGIN:{re.escape(name)} -->\n).*?(<!-- END:{re.escape(name)} -->)", re.S)
    if not pat.search(text):
        raise SystemExit(f"no <!-- BEGIN:{name} --> block in the manual")
    return pat.sub(lambda m: m.group(1) + content + "\n" + m.group(2), text)


def main():
    d = data()
    text = HTML.read_text()
    for e in d["engines"]:
        text = splice(text, f'engine:{e["id"]}', engine_table(e))
    text = splice(text, "engine-index", engine_index_pages(d["engines"]))
    text = splice(text, "presets", presets_pages(d["presets"]))
    text = splice(text, "perf", perf_pages(d["engines"]))
    text = splice(text, "params", params_pages(d["params"]))
    text = re.sub(r"<span data-engines>[^<]*</span>", f'<span data-engines>{len(d["engines"])}</span>', text)
    text = re.sub(r"<span data-presets>[^<]*</span>", f'<span data-presets>{len(d["presets"])}</span>', text)
    text = re.sub(r"<span data-version>[^<]*</span>", f'<span data-version>{d["version"]}</span>', text)
    HTML.write_text(text)
    print(f'filled {len(d["engines"])} engines, {len(d["presets"])} presets, {len(d["params"])} params')


if __name__ == "__main__":
    main()
