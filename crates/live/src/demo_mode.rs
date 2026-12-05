//! Scripted demo mode, used for README screenshots and UI checks:
//!
//! ```text
//! synthmorph_live --demo chords --preset "Soft Organ" --palette Aurora \
//!     --screenshot docs/media/screenshot.png --after 4 [--card Parts] [--set p2_solo=1]
//! ```
//!
//! `--set ID=VALUE` (repeatable) sets a parameter by id, as a plain value, after the
//! preset loads: to show a state no preset has (mute and solo, a split, …).
//!
//! A MIDI phrase (`synthmorph::demo`) is played through a fresh engine at
//! real-time pace instead of an audio device (nothing is heard), looping, and the
//! window saves its own framebuffer and closes.

use crate::shared::Shared;
use eframe::egui;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use synth_core::Event;
use synthmorph::{demo, Column, Engine, MAX_EVENTS};

#[derive(Clone, Default)]
pub struct DemoScript {
    pub phrase: String,
    pub preset: Option<String>,
    pub palette: Option<String>,
    /// The part shown in the bottom cards (1-based on the command line, 0-based here).
    pub part: Option<usize>,
    /// Crop the screenshot to the card with this title.
    pub card: Option<String>,
    pub screenshot: Option<PathBuf>,
    /// Seconds before the screenshot.
    pub after: f32,
    /// Parameters to set after the preset, by id, as plain values.
    pub sets: Vec<(String, f32)>,
    /// Colour the spectrogram by part.
    pub part_colours: bool,
    /// Open the preset menu.
    pub menu: bool,
    /// Open the Engine card's engine menu.
    pub engine_menu: bool,
    /// Show the 16-macro layout test engine on the Engine card.
    pub wide_engine: bool,
    /// Show the Mod cards.
    pub mod_view: bool,
    /// Show the FX cards.
    pub fx_view: bool,
}

/// `ID=VALUE` from the command line.
pub fn parse_set(arg: &str) -> Option<(String, f32)> {
    let (id, v) = arg.split_once('=')?;
    Some((id.trim().to_string(), v.trim().parse().ok()?))
}

const SR: f32 = 48_000.0;
const BLOCK: usize = 512;

/// Play the phrase (looped) through a fresh engine on its own thread, forever.
pub fn start(script: &DemoScript, shared: Arc<Shared>, columns: rtrb::Producer<Column>) -> Result<(), String> {
    let phrase = demo::phrase(&script.phrase)
        .ok_or_else(|| format!("unknown demo phrase '{}' (try: {})", script.phrase, demo::PHRASES.join(", ")))?;
    let loop_len = (demo::length(&phrase) * SR) as u64;
    // event times in samples, sorted
    let timeline: Vec<(u64, synth_core::Msg)> = phrase.iter().map(|&(t, m)| ((t * SR) as u64, m)).collect();
    std::thread::spawn(move || {
        let mut engine = Engine::new(SR, BLOCK, Some(columns), shared.meters.clone(), Some(shared.new_ring()));
        let (mut l, mut r) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
        let mut events = Vec::with_capacity(MAX_EVENTS);
        let start = Instant::now();
        let mut block = 0u64;
        let mut next = 0;
        loop {
            let t0 = block * BLOCK as u64 % loop_len;
            if t0 < BLOCK as u64 {
                next = 0;
            }
            events.clear();
            while next < timeline.len() && timeline[next].0 < t0 + BLOCK as u64 {
                let (t, m) = timeline[next];
                events.push(Event::new(t.saturating_sub(t0) as u32, m));
                next += 1;
            }
            engine.process(&events, &mut l, &mut r, &shared.settings(), true);
            block += 1;
            // keep real-time pace, so the spectrogram scrolls as it does live
            let due = start + Duration::from_secs_f64(block as f64 * BLOCK as f64 / SR as f64);
            if let Some(wait) = due.checked_duration_since(Instant::now()) {
                std::thread::sleep(wait);
            }
        }
    });
    Ok(())
}

/// Ask for a screenshot once `after` seconds have passed, save it when it arrives,
/// then close the window. Returns true once the screenshot has been saved.
pub fn screenshot_step(ctx: &egui::Context, script: &DemoScript, started: Instant, requested: &mut bool, cards: &[(&str, egui::Rect)]) {
    let Some(path) = &script.screenshot else { return };
    if !*requested && started.elapsed().as_secs_f32() >= script.after {
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        *requested = true;
    }
    let shot = ctx.input(|i| {
        i.raw.events.iter().find_map(|e| match e {
            egui::Event::Screenshot { image, .. } => Some(image.clone()),
            _ => None,
        })
    });
    if let Some(mut image) = shot {
        if let Some(title) = &script.card {
            match cards.iter().find(|c| c.0.eq_ignore_ascii_case(title)) {
                Some(&(_, rect)) => image = std::sync::Arc::new(crop(&image, rect.expand(3.0), ctx.pixels_per_point())),
                None => eprintln!("no card titled '{title}' on screen"),
            }
        }
        match save_png(path, &image) {
            Ok(()) => println!("saved {}", path.display()),
            Err(e) => eprintln!("screenshot: {e}"),
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

/// The part of `img` (in pixels) under `rect` (in points).
fn crop(img: &egui::ColorImage, rect: egui::Rect, ppp: f32) -> egui::ColorImage {
    let [w, h] = img.size;
    let x0 = ((rect.left() * ppp).round().max(0.0) as usize).min(w);
    let y0 = ((rect.top() * ppp).round().max(0.0) as usize).min(h);
    let x1 = ((rect.right() * ppp).round().max(0.0) as usize).clamp(x0, w);
    let y1 = ((rect.bottom() * ppp).round().max(0.0) as usize).clamp(y0, h);
    let mut pixels = Vec::with_capacity((x1 - x0) * (y1 - y0));
    for y in y0..y1 {
        pixels.extend_from_slice(&img.pixels[y * w + x0..y * w + x1]);
    }
    egui::ColorImage { size: [x1 - x0, y1 - y0], pixels }
}

fn save_png(path: &std::path::Path, img: &egui::ColorImage) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let [w, h] = img.size;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
    enc.write_header().and_then(|mut w| w.write_image_data(&bytes)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_arguments_parse() {
        assert_eq!(parse_set("p2_solo=1"), Some(("p2_solo".to_string(), 1.0)));
        assert_eq!(parse_set(" p1_keyhi = 59 "), Some(("p1_keyhi".to_string(), 59.0)));
        assert_eq!(parse_set("p1_keyhi"), None);
        assert_eq!(parse_set("p1_keyhi=x"), None);
    }
}
