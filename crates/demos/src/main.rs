//! Renders the sound samples and spectrogram pictures for the README and the gallery.
//!
//! ```text
//! cargo run --release -p synthmorph_demos -- [OUT_DIR]   # the README samples (default: docs/media)
//! cargo run --release -p synthmorph_demos -- --gallery   # every preset × every phrase, + docs/SAMPLES.md
//! ```
//!
//! Every sample is one of the MIDI phrases in `synthmorph::demo` played through the
//! real engine with a factory preset, exactly as the plugin would render it.
//! Needs `lame` (or `ffmpeg`) on PATH for the MP3s; without either it keeps WAVs.

use realfft::RealFftPlanner;
use std::f32::consts::PI;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use synth_core::Event;
use synthmorph::presets::{factory, Preset};
use synthmorph::ui::Palette;
use synthmorph::{demo, Engine, Meters, MAX_EVENTS};

const SR: f32 = 48_000.0;
const BLOCK: usize = 512;
const IMG_W: usize = 960;
const IMG_H: usize = 220;
const GALLERY_W: usize = 480;
const GALLERY_H: usize = 110;
const MIN_HZ: f32 = 30.0;
const MAX_HZ: f32 = 18_000.0;
/// The quietest level drawn (black).
const DB_FLOOR: f32 = -75.0;

/// One README sample: a factory preset playing a phrase.
struct Sample {
    stem: &'static str,
    preset: &'static str,
    phrase: &'static str,
}

/// Add a row for every factory preset (`check_coverage` fails otherwise).
const SAMPLES: &[Sample] = &[
    Sample { stem: "init-chords", preset: "Init", phrase: "chords" },
    Sample { stem: "organ-chords", preset: "Soft Organ", phrase: "chords" },
    Sample { stem: "pluck-arp", preset: "Sine Pluck", phrase: "arp" },
    Sample { stem: "layer-lead", preset: "Wide Layer", phrase: "lead" },
];

/// Play `phrase` through a fresh engine with `preset`, offline. Returns (left, right).
fn render(preset: &Preset, phrase: &str) -> (Vec<f32>, Vec<f32>) {
    let events = demo::phrase(phrase).expect("known phrase");
    let n = (demo::length(&events) * SR) as usize;
    let mut engine = Engine::new(SR, BLOCK, None, Arc::new(Meters::default()), None);
    let settings = preset.settings();
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    let mut block_events = Vec::with_capacity(MAX_EVENTS);
    let mut next = 0;
    let mut start = 0;
    while start < n {
        let len = BLOCK.min(n - start);
        block_events.clear();
        while next < events.len() && ((events[next].0 * SR) as usize) < start + len {
            let t = ((events[next].0 * SR) as usize).saturating_sub(start);
            block_events.push(Event::new(t as u32, events[next].1));
            next += 1;
        }
        engine.process(&block_events, &mut l[start..start + len], &mut r[start..start + len], &settings, false);
        start += len;
    }
    (l, r)
}

/// Render one clip: MP3 (or WAV) plus a spectrogram picture. Returns the audio file's name.
fn clip(out: &Path, stem: &str, preset: &Preset, phrase: &str, (w, h): (usize, usize), kbps: u32) -> String {
    let (mut l, mut r) = render(preset, phrase);
    finish(&mut l, &mut r);
    let mono: Vec<f32> = l.iter().zip(&r).map(|(a, b)| 0.5 * (a + b)).collect();
    spectrogram_png(&out.join(format!("{stem}.png")), &mono, w, h);
    let wav = out.join(format!("{stem}.wav"));
    write_wav(&wav, &l, &r);
    if to_mp3_at(&wav, &out.join(format!("{stem}.mp3")), kbps) {
        let _ = std::fs::remove_file(&wav);
        format!("{stem}.mp3")
    } else {
        format!("{stem}.wav")
    }
}

fn find(presets: &[Preset], name: &str) -> Preset {
    presets.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("no factory preset '{name}'")).clone()
}

/// Every factory preset has at least one README sample.
fn check_coverage(presets: &[Preset]) {
    for p in presets {
        assert!(SAMPLES.iter().any(|s| s.preset == p.name), "no demo sample for preset {}", p.name);
    }
}

/// Every factory preset on every phrase, and docs/SAMPLES.md listing them.
fn gallery(presets: &[Preset]) {
    let out = PathBuf::from("docs/media/gallery");
    std::fs::create_dir_all(&out).expect("create output dir");
    let mut md = String::from(
        "# Sample gallery\n\n\
         Every factory preset playing every demo phrase, through the real engine. Click a picture to listen. \
         Regenerate with `cargo run --release -p synthmorph_demos -- --gallery`.\n\n",
    );
    md.push_str(&format!("| Preset | {} |\n|---|{}\n", demo::PHRASES.join(" | "), "---|".repeat(demo::PHRASES.len())));
    for p in presets {
        md.push_str(&format!("| **{}** |", p.name));
        for phrase in demo::PHRASES {
            let stem = format!("{}-{phrase}", slug(&p.name));
            let audio = clip(&out, &stem, p, phrase, (GALLERY_W, GALLERY_H), 128);
            println!("{}", out.join(&audio).display());
            md.push_str(&format!(" [<img src=\"media/gallery/{stem}.png\" width=\"200\">](media/gallery/{audio}) |"));
        }
        md.push('\n');
    }
    std::fs::write("docs/SAMPLES.md", md).expect("write docs/SAMPLES.md");
    println!("docs/SAMPLES.md");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let presets = factory();
    check_coverage(&presets);
    if args.first().map(String::as_str) == Some("--gallery") {
        gallery(&presets);
        return;
    }
    let out = PathBuf::from(args.first().cloned().unwrap_or_else(|| "docs/media".into()));
    std::fs::create_dir_all(&out).expect("create output dir");
    for s in SAMPLES {
        let audio = clip(&out, s.stem, &find(&presets, s.preset), s.phrase, (IMG_W, IMG_H), 160);
        println!("{}", out.join(audio).display());
    }
}

/// Peak-normalize both channels to -1 dBFS, and fade out the last 0.4 s.
fn finish(l: &mut [f32], r: &mut [f32]) {
    let peak = l.iter().chain(r.iter()).fold(1e-9f32, |m, x| m.max(x.abs()));
    let g = 10f32.powf(-1.0 / 20.0) / peak;
    let fade = (0.4 * SR) as usize;
    let n = l.len();
    for i in 0..n {
        let f = ((n - i) as f32 / fade as f32).min(1.0);
        l[i] *= g * f;
        r[i] *= g * f;
    }
}

fn write_wav(path: &Path, l: &[f32], r: &[f32]) {
    let spec = hound::WavSpec { channels: 2, sample_rate: SR as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).expect("create wav");
    for (a, b) in l.iter().zip(r) {
        w.write_sample((a.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
        w.write_sample((b.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
    }
    w.finalize().unwrap();
}

fn to_mp3_at(wav: &Path, mp3: &Path, kbps: u32) -> bool {
    let rate = kbps.to_string();
    let quiet = || std::process::Stdio::null();
    let lame = std::process::Command::new("lame")
        .args(["--silent", "-b", rate.as_str()])
        .arg(wav)
        .arg(mp3)
        .stderr(quiet())
        .status();
    if lame.map(|s| s.success()).unwrap_or(false) {
        return true;
    }
    std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(wav)
        .args(["-codec:a", "libmp3lame", "-b:a", &format!("{kbps}k")])
        .arg(mp3)
        .stderr(quiet())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// A log-frequency spectrogram of `x` in the app's Magma palette.
fn spectrogram_png(path: &Path, x: &[f32], img_w: usize, img_h: usize) {
    let n = 2048;
    let mut planner = RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n);
    let window: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / n as f32).cos()).collect();
    let gain = window.iter().sum::<f32>() / 2.0;
    let mut buf = fft.make_input_vec();
    let mut spec = fft.make_output_vec();
    let lut = Palette::Magma.lut();
    let hop = x.len().saturating_sub(n) as f32 / (img_w - 1) as f32;
    let hz_to_bin = n as f32 / SR;
    let mut img = vec![0u8; img_w * img_h * 3];
    for col in 0..img_w {
        let start = (col as f32 * hop) as usize;
        for (i, b) in buf.iter_mut().enumerate() {
            *b = x.get(start + i).copied().unwrap_or(0.0) * window[i];
        }
        fft.process(&mut buf, &mut spec).unwrap();
        for row in 0..img_h {
            // each row covers a log-spaced band; take its loudest bin (at least one)
            let f0 = MIN_HZ * (MAX_HZ / MIN_HZ).powf(row as f32 / img_h as f32);
            let f1 = MIN_HZ * (MAX_HZ / MIN_HZ).powf((row + 1) as f32 / img_h as f32);
            let (b0, b1) = ((f0 * hz_to_bin) as usize, ((f1 * hz_to_bin) as usize).max((f0 * hz_to_bin) as usize + 1));
            let m = spec[b0..b1.min(spec.len())].iter().map(|c| c.norm()).fold(0.0f32, f32::max);
            let db = 20.0 * (m / gain).max(1e-9).log10();
            let idx = (((db - DB_FLOOR) / -DB_FLOOR).clamp(0.0, 1.0) * 255.0) as usize;
            let c = lut[idx];
            let at = ((img_h - 1 - row) * img_w + col) * 3;
            img[at..at + 3].copy_from_slice(&[c.r(), c.g(), c.b()]);
        }
    }
    let file = std::fs::File::create(path).expect("create png");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), img_w as u32, img_h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&img).unwrap();
}

/// A file-name slug: "Déjà Vu" -> "deja-vu", "Sample & Hold" -> "sample-hold".
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à' | 'á' | 'â' | 'ä' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_has_a_sample_and_every_sample_a_preset() {
        let presets = factory();
        check_coverage(&presets);
        for s in SAMPLES {
            find(&presets, s.preset);
            assert!(demo::phrase(s.phrase).is_some(), "{}", s.phrase);
        }
    }

    #[test]
    fn a_rendered_phrase_is_audible_and_finite() {
        let (l, r) = render(&Preset::init("Init"), "chords");
        assert!(l.iter().chain(&r).all(|x| x.is_finite()));
        let peak = l.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(peak > 0.05 && peak < 1.5, "peak {peak}");
    }

    #[test]
    fn slugs_are_file_safe() {
        assert_eq!(slug("Soft Organ"), "soft-organ");
        assert_eq!(slug("Déjà Vu"), "deja-vu");
    }
}
