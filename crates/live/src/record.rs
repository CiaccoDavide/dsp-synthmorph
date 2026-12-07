//! Showcase video recording, in lockstep with the window:
//!
//! ```text
//! synthmorph_live --record walnut [--out DIR] [--only NAME]...   # one engine's presets, 15 s each
//! synthmorph_live --record songs  [--out DIR] [--only NAME]...   # the multi-part songs, 30 s each
//! ```
//!
//! Each window frame advances a fresh engine by exactly one video frame of audio
//! (48 kHz / 30 fps = 1600 samples), draws the UI, and asks for a screenshot; the
//! image arrives the next frame and goes to an `ffmpeg` child as raw RGBA. So the
//! video is smooth and in sync however slow a frame is. Nothing plays live: the
//! engine runs on the UI thread, outside the real-time path.
//!
//! The audio goes to a WAV, each piece brought to the same peak, and is muxed in at
//! the end with the chapters. Next to `<name>.mp4` goes `<name>.txt`: a title,
//! a description and the YouTube chapter lines, ready to paste.

use crate::shared::Shared;
use eframe::egui::{self, pos2, vec2, Color32, FontId, Rect};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::Arc;
use std::thread::JoinHandle;
use synth_core::{EngineKind, Event, Msg, Settings};
use synthmorph::presets::{Preset, PresetBank, Slot};
use synthmorph::specs::{self, Gp, P};
use synthmorph::ui::{skins, theme, Gui};
use synthmorph::{showcase, Column, Engine, MAX_EVENTS};

const SR: f32 = 48_000.0;
const FPS: usize = 30;
const FRAME: usize = SR as usize / FPS;
/// `FRAME` in blocks no longer than the engine's.
const BLOCK: usize = 400;
/// The video is scaled and padded to this, on the app's background.
const OUT_W: usize = 2560;
const OUT_H: usize = 1440;
/// Each piece's peak in the soundtrack, and the most it may be raised to get there.
const PEAK_DB: f32 = -1.0;
const MAX_GAIN_DB: f32 = 18.0;
/// How long the caption stays, then fades.
const CAPTION_S: f32 = 4.0;
const FADE_S: f32 = 0.6;
pub const REPO: &str = "https://github.com/CiaccoDavide/dsp-synthmorph";

#[derive(Clone, Debug, Default)]
pub struct RecordArgs {
    /// An engine id (`walnut`) or `songs`.
    pub what: String,
    pub out: Option<PathBuf>,
    /// Only these presets or songs (for a quick check).
    pub only: Vec<String>,
}

/// One preset's piece, or one song.
struct Segment {
    preset: Preset,
    /// The preset's place in the bank, for the header pill.
    slot: Option<Slot>,
    events: Vec<(usize, Msg)>,
    tempo: f32,
    samples: usize,
    title: String,
    /// The engine (presets) or the style (songs), in its colour.
    tag: (String, Color32),
    line: String,
    /// Songs: their parts, in part colours.
    parts: Vec<String>,
    part_colours: bool,
}

/// What the video is: its file stem, its title and its blurb.
struct Video {
    stem: String,
    title: String,
    blurb: String,
}

pub struct Recorder {
    video: Video,
    out: PathBuf,
    segments: Vec<Segment>,
    seg: usize,
    /// Samples into the current segment.
    pos: usize,
    engine: Option<Engine>,
    columns: Option<rtrb::Consumer<Column>>,
    settings: Settings,
    next_event: usize,
    l: Vec<f32>,
    r: Vec<f32>,
    block_events: Vec<Event>,
    /// The soundtrack, per segment (left, right).
    audio: Vec<(Vec<f32>, Vec<f32>)>,
    encoder: Option<Encoder>,
    waiting: Option<std::time::Instant>,
    frames: usize,
    started: std::time::Instant,
    pub finished: bool,
}

struct Encoder {
    tx: Option<SyncSender<Vec<u8>>>,
    writer: Option<JoinHandle<()>>,
    child: Child,
    size: [usize; 2],
}

impl Recorder {
    /// The segments of `args.what`, with the song presets added to `bank` so the pill can name them.
    pub fn new(args: &RecordArgs, bank: &mut PresetBank) -> Result<Self, String> {
        let out = args.out.clone().unwrap_or_else(default_out);
        std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        let wanted = |name: &str| args.only.is_empty() || args.only.iter().any(|n| n.eq_ignore_ascii_case(name));
        let (video, segments) = if args.what == "songs" {
            let mut segs = Vec::new();
            for song in showcase::songs().into_iter().filter(|s| wanted(s.name)) {
                let preset = showcase::song_preset(&song);
                bank.factory.push(preset.clone());
                let slot = bank.find_by_name(song.name);
                segs.push(Segment {
                    slot,
                    events: timeline(&song.events),
                    tempo: song.tempo,
                    samples: (showcase::SONG_SLOT * SR) as usize,
                    title: song.name.to_string(),
                    tag: (song.style.to_string(), theme::VIOLET),
                    line: format!("{} parts, each on its own MIDI channel", song.parts.len()),
                    parts: song.parts.iter().map(|p| p.0.to_string()).collect(),
                    part_colours: true,
                    preset,
                });
            }
            let blurb = "Twenty short pieces, each played by several parts of one Synthmorph rack: every part a different instrument on its own MIDI channel. The spectrogram is coloured by part.".to_string();
            (Video { stem: "songs".into(), title: "Synthmorph: 20 multi-part pieces".into(), blurb }, segs)
        } else {
            let kind = EngineKind::ALL
                .into_iter()
                .find(|k| k.info().id.eq_ignore_ascii_case(&args.what) || k.info().name.eq_ignore_ascii_case(&args.what))
                .ok_or_else(|| format!("no engine '{}' (an engine id, or 'songs')", args.what))?;
            let info = kind.info();
            let mut segs = Vec::new();
            for p in bank.factory.iter().filter(|p| p.main_engine() == kind && wanted(&p.name)) {
                let e = showcase::entry(&p.name).ok_or_else(|| format!("{}: no showcase entry", p.name))?;
                let t = showcase::piece(e);
                segs.push(Segment {
                    preset: p.clone(),
                    slot: bank.find_by_name(&p.name),
                    events: timeline(&t.events),
                    tempo: t.tempo,
                    samples: (showcase::SLOT * SR) as usize,
                    title: p.name.clone(),
                    tag: (info.name.to_string(), skins::list_colour(kind)),
                    line: t.style,
                    parts: Vec::new(),
                    part_colours: false,
                });
            }
            let blurb = format!("{}. {} presets, each one alone, with a short piece written for what it does best.", info.blurb.trim_end_matches('.'), segs.len());
            (Video { stem: info.id.to_string(), title: format!("Synthmorph: {} ({} presets)", info.name, segs.len()), blurb }, segs)
        };
        if segments.is_empty() {
            return Err(format!("nothing to record for '{}'", args.what));
        }
        Ok(Self {
            video,
            out,
            segments,
            seg: 0,
            pos: 0,
            engine: None,
            columns: None,
            settings: Settings::default(),
            next_event: 0,
            l: vec![0.0; BLOCK],
            r: vec![0.0; BLOCK],
            block_events: Vec::with_capacity(MAX_EVENTS),
            audio: Vec::new(),
            encoder: None,
            waiting: None,
            frames: 0,
            started: std::time::Instant::now(),
            finished: false,
        })
    }

    /// Before the UI draws: take the last frame's screenshot, then advance one frame.
    /// Returns false while waiting for a screenshot (the UI then draws the same state).
    pub fn before_draw(&mut self, ctx: &egui::Context, gui: &mut Gui, shared: &Arc<Shared>) -> bool {
        let shot = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = shot {
            if self.waiting.take().is_some() {
                if let Err(e) = self.write_frame(&image) {
                    eprintln!("record: {e}");
                    self.finished = true;
                    return false;
                }
            }
        }
        if let Some(t) = self.waiting {
            // a screenshot can be lost when the window is hidden: ask again
            if t.elapsed().as_secs_f32() > 2.0 {
                self.waiting = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
                self.waiting = Some(std::time::Instant::now());
            }
            return false;
        }
        if self.seg == self.segments.len() {
            if !self.finished {
                if let Err(e) = self.finish() {
                    eprintln!("record: {e}");
                }
                self.finished = true;
            }
            return false;
        }
        if self.pos == 0 {
            self.start_segment(gui, shared);
        }
        self.advance(gui);
        true
    }

    /// After the UI draws: the caption, and the screenshot of this frame.
    pub fn after_draw(&mut self, ctx: &egui::Context, gui: &Gui, advanced: bool) {
        if let Some(seg) = self.current() {
            let spectrogram = gui.card_rects().into_iter().find(|c| c.0 == "Spectrogram").map(|c| c.1);
            if let Some(rect) = spectrogram {
                let t = self.pos as f32 / SR;
                caption(ctx, rect, seg, t, self.seg + 1, self.segments.len());
            }
        }
        if advanced {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            self.waiting = Some(std::time::Instant::now());
        }
    }

    /// The segment on screen (the one just advanced).
    fn current(&self) -> Option<&Segment> {
        if self.pos == 0 {
            self.seg.checked_sub(1).and_then(|i| self.segments.get(i))
        } else {
            self.segments.get(self.seg)
        }
    }

    fn start_segment(&mut self, gui: &mut Gui, shared: &Arc<Shared>) {
        let seg = &self.segments[self.seg];
        shared.load(&seg.preset);
        // the piece's tempo, as a host would give it
        shared.values[specs::index(P::Global(Gp::Tempo))].set(seg.tempo);
        gui.presets.current = seg.slot;
        gui.view.part_colours = seg.part_colours;
        let (tx, rx) = rtrb::RingBuffer::new(synthmorph::COLUMNS);
        // a fresh engine: no tail from the last piece
        self.engine = Some(Engine::new(SR, BLOCK, Some(tx), shared.meters.clone(), Some(shared.new_ring())));
        self.columns = Some(rx);
        self.settings = shared.settings();
        self.next_event = 0;
        self.audio.push((Vec::with_capacity(seg.samples), Vec::with_capacity(seg.samples)));
        let total = self.segments.len();
        println!("{}/{total} {} · {}", self.seg + 1, seg.title, seg.line);
    }

    /// One video frame of audio, its spectrogram columns to the view.
    fn advance(&mut self, gui: &mut Gui) {
        let seg = &self.segments[self.seg];
        let engine = self.engine.as_mut().expect("segment started");
        let (al, ar) = self.audio.last_mut().expect("segment started");
        let mut done = 0;
        while done < FRAME {
            let start = self.pos + done;
            self.block_events.clear();
            while self.next_event < seg.events.len() && seg.events[self.next_event].0 < start + BLOCK && self.block_events.len() < MAX_EVENTS {
                let (t, m) = seg.events[self.next_event];
                self.block_events.push(Event::new(t.saturating_sub(start) as u32, m));
                self.next_event += 1;
            }
            engine.process(&self.block_events, &mut self.l, &mut self.r, &self.settings, true);
            al.extend_from_slice(&self.l);
            ar.extend_from_slice(&self.r);
            done += BLOCK;
        }
        if let Some(rx) = &mut self.columns {
            while let Ok(col) = rx.pop() {
                gui.view.push(&col);
            }
        }
        self.pos += FRAME;
        if self.pos >= seg.samples {
            self.seg += 1;
            self.pos = 0;
        }
    }

    fn write_frame(&mut self, image: &egui::ColorImage) -> Result<(), String> {
        if self.encoder.is_none() {
            self.encoder = Some(Encoder::start(image.size, &self.tmp("video.mp4"))?);
        }
        let enc = self.encoder.as_mut().expect("just started");
        if image.size != enc.size {
            return Err(format!("the window changed size ({:?} → {:?}): keep it as it was", enc.size, image.size));
        }
        let bytes = image.as_raw().to_vec();
        let tx = enc.tx.as_ref().expect("open");
        // a frame shows the audio up to its end: the first one twice puts the picture
        // in step with the sound (the extra frame at the end is cut when muxing)
        if self.frames == 0 {
            tx.send(bytes.clone()).map_err(|_| "ffmpeg stopped".to_string())?;
        }
        tx.send(bytes).map_err(|_| "ffmpeg stopped".to_string())?;
        self.frames += 1;
        if self.frames.is_multiple_of(FPS * 15) {
            let video_s = self.frames as f32 / FPS as f32;
            let wall = self.started.elapsed().as_secs_f32();
            println!("  {:.0} s of video in {:.0} s ({:.2}× real time)", video_s, wall, video_s / wall);
        }
        Ok(())
    }

    fn tmp(&self, what: &str) -> PathBuf {
        self.out.join(format!(".{}-{what}", self.video.stem))
    }

    /// Close the video, write the soundtrack, mux both with the chapters, and write the text.
    fn finish(&mut self) -> Result<(), String> {
        let enc = self.encoder.take().ok_or("no frames were recorded")?;
        enc.close()?;
        let wav = self.tmp("audio.wav");
        let (l, r) = soundtrack(&mut self.audio);
        write_wav(&wav, &l, &r).map_err(|e| format!("{}: {e}", wav.display()))?;
        let chapters = self.chapters();
        let meta = self.tmp("chapters.ffmeta");
        std::fs::write(&meta, ffmetadata(&self.video.title, &chapters, l.len())).map_err(|e| e.to_string())?;
        let video = self.tmp("video.mp4");
        let mp4 = self.out.join(format!("{}.mp4", self.video.stem));
        let status = Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-i"])
            .arg(&video)
            .arg("-i")
            .arg(&wav)
            .arg("-i")
            .arg(&meta)
            .args(["-t", &format!("{:.6}", l.len() as f64 / SR as f64)])
            .args(["-map", "0:v", "-map", "1:a", "-map_metadata", "2", "-map_chapters", "2", "-c:v", "copy", "-c:a", "aac", "-b:a", "320k", "-movflags", "+faststart"])
            .arg(&mp4)
            .status()
            .map_err(|e| format!("ffmpeg: {e}"))?;
        if !status.success() {
            return Err("ffmpeg could not mux the video".into());
        }
        for f in [video, wav, meta] {
            let _ = std::fs::remove_file(f);
        }
        let txt = self.out.join(format!("{}.txt", self.video.stem));
        std::fs::write(&txt, self.description(&chapters)).map_err(|e| e.to_string())?;
        let secs = l.len() as f32 / SR;
        println!("wrote {} ({}:{:02}, {} frames) and {}", mp4.display(), secs as u32 / 60, secs as u32 % 60, self.frames, txt.display());
        Ok(())
    }

    /// (start in seconds, title) per segment.
    fn chapters(&self) -> Vec<(f32, String)> {
        let mut t = 0.0;
        self.segments
            .iter()
            .map(|s| {
                let c = (t, s.title.clone());
                t += s.samples as f32 / SR;
                c
            })
            .collect()
    }

    fn description(&self, chapters: &[(f32, String)]) -> String {
        let mut s = format!("{}\n\n{}\n\nSynthmorph is a free, open-source multi-timbral synthesizer (CLAP, VST3 and standalone): {REPO}\n\n", self.video.title, self.video.blurb);
        for ((t, name), seg) in chapters.iter().zip(&self.segments) {
            let detail = if seg.parts.is_empty() { seg.line.clone() } else { format!("{}: {}", seg.tag.0, seg.parts.join(", ")) };
            s += &format!("{} {name} ({detail})\n", stamp(*t));
        }
        s
    }
}

impl Encoder {
    fn start(size: [usize; 2], path: &Path) -> Result<Self, String> {
        let codec = if has_encoder("h264_videotoolbox") {
            vec!["-c:v", "h264_videotoolbox", "-b:v", "14M", "-profile:v", "high"]
        } else {
            vec!["-c:v", "libx264", "-preset", "medium", "-crf", "16"]
        };
        let bg = format!("0x{:02x}{:02x}{:02x}", theme::BG.r(), theme::BG.g(), theme::BG.b());
        let filter = format!(
            "scale={OUT_W}:{OUT_H}:force_original_aspect_ratio=decrease:flags=lanczos,pad={OUT_W}:{OUT_H}:(ow-iw)/2:(oh-ih)/2:color={bg},format=yuv420p"
        );
        let mut child = Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", size[0], size[1]), "-r", &FPS.to_string(), "-i", "-"])
            .args(["-vf", &filter, "-r", &FPS.to_string()])
            .args(&codec)
            .arg(path)
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| format!("ffmpeg (is it installed?): {e}"))?;
        let mut stdin = child.stdin.take().expect("piped");
        // frames go through a short queue, so encoding overlaps drawing
        let (tx, rx) = sync_channel::<Vec<u8>>(4);
        let writer = std::thread::spawn(move || {
            for frame in rx {
                if stdin.write_all(&frame).is_err() {
                    break;
                }
            }
        });
        Ok(Self { tx: Some(tx), writer: Some(writer), child, size })
    }

    fn close(mut self) -> Result<(), String> {
        drop(self.tx.take());
        if let Some(w) = self.writer.take() {
            let _ = w.join();
        }
        let status = self.child.wait().map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("ffmpeg could not encode the video".into())
        }
    }
}

fn has_encoder(name: &str) -> bool {
    Command::new("ffmpeg")
        .args(["-hide_banner", "-encoders"])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(name))
}

fn default_out() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join("Movies").join("Synthmorph Showcase")
}

/// Event times in samples.
fn timeline(events: &[synthmorph::demo::Timed]) -> Vec<(usize, Msg)> {
    events.iter().map(|&(t, m)| ((t * SR) as usize, m)).collect()
}

/// The segments joined, each brought to the same peak (a quiet one raised at most `MAX_GAIN_DB`).
fn soundtrack(segments: &mut [(Vec<f32>, Vec<f32>)]) -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = (Vec::new(), Vec::new());
    for (a, b) in segments.iter_mut() {
        let peak = a.iter().chain(b.iter()).fold(1e-9f32, |m, x| m.max(x.abs()));
        let gain = (10f32.powf(PEAK_DB / 20.0) / peak).min(10f32.powf(MAX_GAIN_DB / 20.0));
        l.extend(a.iter().map(|x| x * gain));
        r.extend(b.iter().map(|x| x * gain));
    }
    (l, r)
}

/// 32-bit float stereo WAV.
fn write_wav(path: &Path, l: &[f32], r: &[f32]) -> std::io::Result<()> {
    let n = l.len().min(r.len());
    let data = (n * 8) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&(SR as u32).to_le_bytes());
    out.extend_from_slice(&(SR as u32 * 8).to_le_bytes());
    out.extend_from_slice(&8u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for i in 0..n {
        out.extend_from_slice(&l[i].clamp(-1.0, 1.0).to_le_bytes());
        out.extend_from_slice(&r[i].clamp(-1.0, 1.0).to_le_bytes());
    }
    std::fs::write(path, out)
}

/// Chapters embedded in the MP4, in ffmpeg's metadata format.
fn ffmetadata(title: &str, chapters: &[(f32, String)], samples: usize) -> String {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('=', "\\=").replace(';', "\\;").replace('#', "\\#");
    let mut s = format!(";FFMETADATA1\ntitle={}\n", esc(title));
    let end_ms = (samples as f32 / SR * 1000.0) as u64;
    for (i, (t, name)) in chapters.iter().enumerate() {
        let start = (t * 1000.0) as u64;
        let end = chapters.get(i + 1).map_or(end_ms, |c| (c.0 * 1000.0) as u64);
        s += &format!("[CHAPTER]\nTIMEBASE=1/1000\nSTART={start}\nEND={end}\ntitle={}\n", esc(name));
    }
    s
}

/// `m:ss`, or `h:mm:ss` from an hour, as YouTube reads chapters.
fn stamp(t: f32) -> String {
    let s = t.round() as u32;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// The name of what plays, over the spectrogram's top left; it fades after a few seconds.
fn caption(ctx: &egui::Context, card: Rect, seg: &Segment, t: f32, n: usize, of: usize) {
    let a = (t / 0.25).min(1.0) * (1.0 - ((t - CAPTION_S) / FADE_S).clamp(0.0, 1.0));
    if a <= 0.0 {
        return;
    }
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("record-caption")));
    let fade = |c: Color32| c.gamma_multiply(a);
    let title = p.layout_no_wrap(seg.title.clone(), FontId::proportional(30.0), fade(theme::TEXT));
    let tag = p.layout_no_wrap(seg.tag.0.to_uppercase(), FontId::proportional(12.0), fade(seg.tag.1));
    let count = p.layout_no_wrap(format!("{n} / {of}"), theme::mono(11.0), fade(theme::DIM));
    let line = p.layout_no_wrap(seg.line.clone(), FontId::proportional(14.0), fade(theme::MUTED));
    let parts: Vec<_> = seg
        .parts
        .iter()
        .enumerate()
        .map(|(i, name)| p.layout_no_wrap(name.clone(), FontId::proportional(14.0), fade(theme::PART_COLORS[i % 8])))
        .collect();
    let parts_w: f32 = parts.iter().map(|g| g.size().x + 30.0).sum();
    let pad = 16.0;
    let w = [title.size().x, tag.size().x + 14.0 + count.size().x, line.size().x, parts_w].into_iter().fold(0.0, f32::max) + 2.0 * pad;
    let h = pad * 2.0 + tag.size().y + 6.0 + title.size().y + 6.0 + line.size().y + if parts.is_empty() { 0.0 } else { 8.0 + parts[0].size().y };
    let rect = Rect::from_min_size(card.min + vec2(18.0, 40.0), vec2(w, h));
    p.rect_filled(rect, 8.0, Color32::from_rgba_unmultiplied(11, 10, 18, (215.0 * a) as u8));
    p.rect_stroke(rect, 8.0, egui::Stroke::new(1.0_f32, fade(theme::CARD_BORDER)), egui::StrokeKind::Inside);
    let mut y = rect.top() + pad;
    let x = rect.left() + pad;
    p.galley(pos2(x, y), tag.clone(), Color32::WHITE);
    p.galley(pos2(x + tag.size().x + 14.0, y), count, Color32::WHITE);
    y += tag.size().y + 6.0;
    p.galley(pos2(x, y), title.clone(), Color32::WHITE);
    y += title.size().y + 6.0;
    p.galley(pos2(x, y), line.clone(), Color32::WHITE);
    y += line.size().y + 8.0;
    let mut px = x;
    for (i, g) in parts.into_iter().enumerate() {
        p.circle_filled(pos2(px + 4.0, y + g.size().y / 2.0), 4.0, fade(theme::PART_COLORS[i % 8]));
        px += 12.0;
        let gw = g.size().x;
        p.galley(pos2(px, y), g, Color32::WHITE);
        px += gw + 18.0;
    }
}

/// Use a factory-only bank while recording, so the user's presets never show.
pub fn bank() -> PresetBank {
    PresetBank::with_dir(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapter_stamps_read_as_youtube_expects() {
        assert_eq!(stamp(0.0), "0:00");
        assert_eq!(stamp(15.0), "0:15");
        assert_eq!(stamp(615.0), "10:15");
        assert_eq!(stamp(3615.0), "1:00:15");
    }

    #[test]
    fn every_engine_video_has_youtube_chapters() {
        // YouTube: the first at 0:00, at least 3, each at least 10 s
        let bank = bank();
        for kind in EngineKind::ALL {
            let n = bank.factory.iter().filter(|p| p.main_engine() == kind).count();
            assert!(n >= 3, "{}: {n} presets, YouTube needs 3 chapters", kind.info().id);
        }
        const { assert!(showcase::SLOT >= 10.0 && showcase::SONG_SLOT >= 10.0) };
        assert!(showcase::songs().len() >= 3);
    }

    #[test]
    fn the_soundtrack_brings_each_piece_to_the_same_peak() {
        let mut segs = vec![(vec![0.5, -0.25], vec![0.0, 0.1]), (vec![0.01, 0.0], vec![-0.02, 0.0])];
        let (l, r) = soundtrack(&mut segs);
        let target = 10f32.powf(PEAK_DB / 20.0);
        assert!((l[0] - target).abs() < 1e-5);
        // the quiet one is raised at most MAX_GAIN_DB
        let raised = r[2].abs() / 0.02;
        assert!((raised - 10f32.powf(MAX_GAIN_DB / 20.0)).abs() < 1e-3, "{raised}");
    }

    #[test]
    fn a_frame_is_a_whole_number_of_blocks() {
        assert_eq!(FRAME % BLOCK, 0);
        assert_eq!((showcase::SLOT * SR) as usize % FRAME, 0);
        assert_eq!((showcase::SONG_SLOT * SR) as usize % FRAME, 0);
    }
}
