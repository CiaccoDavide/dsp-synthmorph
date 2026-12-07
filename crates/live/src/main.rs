//! `synthmorph_live`: play Synthmorph from a MIDI keyboard, the computer keyboard or
//! the on-screen keys, through any output device.
//!
//! ```text
//! synthmorph_live                 # default output, every MIDI input
//! synthmorph_live --list
//! synthmorph_live --output "JBL" [--sample-rate 48000] [--period 256] [--midi "Keystation"]
//! synthmorph_live --demo chords --preset "Soft Organ" [--palette Aurora] [--part 2] [--card Parts] [--screenshot out.png --after 4]
//!                 [--set p2_mute=1]... [--part-colours] [--menu] [--engine-menu] [--mod] [--fx] [--wide-engine]
//! synthmorph_live --record walnut|songs [--out DIR] [--only NAME]...   # showcase videos (see record.rs)
//! ```

mod audio;
mod demo_mode;
mod record;
mod midi;
mod shared;

use eframe::egui;
use shared::Shared;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use synth_core::{Msg, PARTS};
use synthmorph::presets::{self, Preset};
use synthmorph::specs::{self, specs};
use synthmorph::ui::{self, theme, Gui, ParamAccess};
use synthmorph::{Column, Meters};

fn usage() -> ! {
    eprintln!(
        "usage: synthmorph_live [--list] [--output NAME] [--sample-rate HZ] [--period FRAMES] [--midi NAME | --no-midi]\n\
         \x20      synthmorph_live --demo {} [--preset NAME] [--palette NAME] [--part N] [--card TITLE] [--set ID=VALUE]... [--part-colours] [--menu] [--engine-menu] [--mod] [--fx] [--wide-engine] [--screenshot PNG] [--after SECONDS]\n\
         \x20      synthmorph_live --record ENGINE|songs [--out DIR] [--only NAME]...   (showcase video, needs ffmpeg; --engines lists the ids)\n\
         Device and port names can be partial (case-insensitive).",
        synthmorph::demo::PHRASES.join("|")
    );
    std::process::exit(2)
}

struct Args {
    audio: audio::Options,
    midi: Option<String>,
    no_midi: bool,
    demo: Option<demo_mode::DemoScript>,
    record: Option<record::RecordArgs>,
}

fn parse_args() -> Args {
    let mut a = Args { audio: audio::Options::default(), midi: None, no_midi: false, demo: None, record: None };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| usage());
        let demo = &mut a.demo;
        match arg.as_str() {
            "--list" | "-l" => {
                print!("{}", audio::list_devices());
                std::process::exit(0)
            }
            "--engines" => {
                // the ids `--record` takes, in the engine list's order
                for k in synth_core::EngineKind::ALL {
                    println!("{}", k.info().id);
                }
                std::process::exit(0)
            }
            "--output" | "-o" => a.audio.output = Some(val()),
            "--sample-rate" | "-r" => a.audio.sample_rate = Some(val().parse().unwrap_or_else(|_| usage())),
            "--period" | "-p" => a.audio.period = Some(val().parse().unwrap_or_else(|_| usage())),
            "--midi" => a.midi = Some(val()),
            "--no-midi" => a.no_midi = true,
            "--demo" => demo.get_or_insert_with(Default::default).phrase = val(),
            "--record" => a.record.get_or_insert_with(Default::default).what = val(),
            "--out" => a.record.get_or_insert_with(Default::default).out = Some(val().into()),
            "--only" => a.record.get_or_insert_with(Default::default).only.push(val()),
            "--preset" => demo.get_or_insert_with(Default::default).preset = Some(val()),
            "--palette" => demo.get_or_insert_with(Default::default).palette = Some(val()),
            "--part" => {
                let n: usize = val().parse().unwrap_or_else(|_| usage());
                demo.get_or_insert_with(Default::default).part = Some(n.clamp(1, PARTS) - 1);
            }
            "--card" => demo.get_or_insert_with(Default::default).card = Some(val()),
            "--screenshot" => demo.get_or_insert_with(Default::default).screenshot = Some(val().into()),
            "--after" => demo.get_or_insert_with(Default::default).after = val().parse().unwrap_or_else(|_| usage()),
            "--part-colours" => demo.get_or_insert_with(Default::default).part_colours = true,
            "--menu" => demo.get_or_insert_with(Default::default).menu = true,
            "--engine-menu" => demo.get_or_insert_with(Default::default).engine_menu = true,
            "--wide-engine" => demo.get_or_insert_with(Default::default).wide_engine = true,
            "--mod" => demo.get_or_insert_with(Default::default).mod_view = true,
            "--fx" => demo.get_or_insert_with(Default::default).fx_view = true,
            "--set" => {
                let set = demo_mode::parse_set(&val()).unwrap_or_else(|| usage());
                demo.get_or_insert_with(Default::default).sets.push(set);
            }
            _ => usage(),
        }
    }
    if let Some(d) = &mut a.demo {
        if d.phrase.is_empty() {
            d.phrase = "chords".into();
        }
        if d.after <= 0.0 {
            d.after = 4.0;
        }
    }
    a
}

struct App {
    shared: Arc<Shared>,
    rx: rtrb::Consumer<Column>,
    gui: Gui,
    opts: audio::Options,
    running: Option<audio::Running>,
    midi: Option<midi::Midi>,
    error: Option<String>,
    outputs: Vec<String>,
    demo: Option<demo_mode::DemoScript>,
    started: std::time::Instant,
    screenshot_requested: bool,
    rec: Option<record::Recorder>,
}

impl App {
    fn new(args: Args) -> Self {
        let (_, rx) = rtrb::RingBuffer::new(1);
        let shared = Arc::new(Shared::default());
        // pick up where the last session left off (a demo starts from its preset instead)
        if args.demo.is_none() && args.record.is_none() {
            if let Some(p) = session_path().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| Preset::from_json(&t).ok()) {
                shared.load(&p);
            }
        }
        let midi = (!args.no_midi && args.demo.is_none() && args.record.is_none()).then(|| midi::connect(args.midi.as_deref(), shared.clone()));
        let mut gui = Gui::default();
        let rec = args.record.as_ref().map(|r| {
            gui = Gui::with_presets(record::bank());
            record::Recorder::new(r, &mut gui.presets).unwrap_or_else(|e| {
                eprintln!("{e}");
                std::process::exit(2)
            })
        });
        let mut app = Self {
            shared,
            rx,
            gui,
            opts: args.audio,
            running: None,
            midi,
            error: None,
            outputs: audio::output_names(),
            demo: args.demo,
            started: std::time::Instant::now(),
            screenshot_requested: false,
            rec,
        };
        match app.demo.clone() {
            _ if app.rec.is_some() => {}
            None => app.restart(),
            Some(script) => app.start_demo(&script),
        }
        app
    }

    fn start_demo(&mut self, script: &demo_mode::DemoScript) {
        if let Some(name) = &script.preset {
            match self.gui.presets.find_by_name(name) {
                Some(slot) => {
                    if let Some(p) = self.gui.presets.get(slot).cloned() {
                        self.shared.load(&p);
                    }
                    self.gui.presets.current = Some(slot);
                }
                None => eprintln!("no preset named '{name}'"),
            }
        }
        // the phrase's tempo, as a host would give it
        self.shared.values[specs::index(specs::P::Global(specs::Gp::Tempo))].set(synthmorph::demo::tempo(&script.phrase));
        for (id, v) in &script.sets {
            match specs().iter().position(|s| s.id == id) {
                Some(i) => self.shared.values[i].set(v.clamp(specs()[i].min, specs()[i].max)),
                None => eprintln!("no parameter with id '{id}'"),
            }
        }
        if let Some(pal) = script.palette.as_deref().and_then(|n| ui::Palette::ALL.into_iter().find(|p| p.name().eq_ignore_ascii_case(n))) {
            self.gui.view.set_palette(pal);
        }
        if let Some(part) = script.part {
            self.gui.part = part;
        }
        self.gui.view.part_colours = script.part_colours;
        self.gui.open_preset_menu = script.menu;
        self.gui.open_engine_menu = script.engine_menu;
        self.gui.page = if script.fx_view {
            ui::Page::Fx
        } else if script.mod_view {
            ui::Page::Mod
        } else {
            ui::Page::Play
        };
        if script.wide_engine {
            self.gui.engine_override = Some(&ui::WIDE_TEST_ENGINE);
        }
        let (tx, rx) = rtrb::RingBuffer::new(synthmorph::COLUMNS);
        self.rx = rx;
        if let Err(e) = demo_mode::start(script, self.shared.clone(), tx) {
            eprintln!("{e}");
            self.error = Some(e);
        }
    }

    /// (Re)open the output stream with the device in `self.opts`.
    fn restart(&mut self) {
        self.running = None;
        let (tx, rx) = rtrb::RingBuffer::new(synthmorph::COLUMNS);
        self.rx = rx;
        match audio::start(&self.opts, self.shared.clone(), tx) {
            Ok(r) => {
                println!("Synthmorph live: {} at {} Hz", r.output_name, r.sample_rate);
                self.opts.output = Some(r.output_name.clone());
                self.running = Some(r);
                self.error = None;
            }
            Err(e) => {
                eprintln!("{e}");
                self.error = Some(e.lines().next().unwrap_or_default().to_string());
            }
        }
    }

    fn status_line(&self) -> String {
        let Some(r) = &self.running else { return "no audio".into() };
        let midi = match &self.midi {
            Some(m) if !m.ports.is_empty() => m.ports.join(", "),
            _ => "none".into(),
        };
        format!(
            "{} Hz   dsp {:.0}%   errors {}   midi: {}",
            r.sample_rate,
            self.shared.dsp_load.get() * 100.0,
            self.shared.underruns.load(Relaxed),
            midi
        )
    }
}

/// The shared UI reads and writes the lock-free atomics directly.
struct LiveAccess<'a>(&'a Shared);

impl ParamAccess for LiveAccess<'_> {
    fn norm(&self, i: usize) -> f32 {
        specs::to_norm(&specs()[i], self.0.values[i].get())
    }
    fn default_norm(&self, i: usize) -> f32 {
        specs::to_norm(&specs()[i], specs()[i].default)
    }
    fn begin(&self, _: usize) {}
    fn set_norm(&self, i: usize, v: f32) {
        self.0.values[i].set(specs::from_norm(&specs()[i], v));
    }
    fn end(&self, _: usize) {}
    fn meters(&self) -> &Meters {
        &self.0.meters
    }
    fn send(&self, msg: Msg) {
        self.0.send(msg);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let advanced = match &mut self.rec {
            Some(rec) => rec.before_draw(ctx, &mut self.gui, &self.shared),
            None => false,
        };
        while let Ok(col) = self.rx.pop() {
            self.gui.view.push(&col);
        }
        let status = self.status_line();
        let current = self.opts.output.clone().unwrap_or_default();
        let mut picked = None;
        let mut rescan = false;
        let error = self.error.clone();
        let outputs = &self.outputs;
        let mut footer = |ui: &mut egui::Ui| {
            ui.horizontal(|ui| {
                ui.label(theme::spaced("out", 9.0, theme::DIM, 1.5));
                egui::ComboBox::from_id_salt("out-dev").width(220.0).selected_text(egui::RichText::new(&current).size(11.0)).show_ui(ui, |ui| {
                    for n in outputs {
                        if ui.selectable_label(*n == current, n).clicked() && *n != current {
                            picked = Some(n.clone());
                        }
                    }
                });
                rescan = ui.button("↻").on_hover_text("Re-scan audio devices").clicked();
                ui.add_space(14.0);
                let text = match &error {
                    Some(e) => egui::RichText::new(e).font(theme::mono(10.0)).color(theme::ROSE),
                    None => egui::RichText::new(&status).font(theme::mono(10.0)).color(theme::DIM),
                };
                ui.label(text);
            });
        };
        // a demo looks like the plugin: no device footer
        let footer: Option<&mut dyn FnMut(&mut egui::Ui)> = if self.demo.is_some() || self.rec.is_some() { None } else { Some(&mut footer) };
        ui::draw(ctx, &LiveAccess(&self.shared), &mut self.gui, footer);
        if let Some(rec) = &mut self.rec {
            rec.after_draw(ctx, &self.gui, advanced);
            if rec.finished {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if let Some(script) = &self.demo {
            demo_mode::screenshot_step(ctx, script, self.started, &mut self.screenshot_requested, &self.gui.card_rects());
        }
        if rescan {
            self.outputs = audio::output_names();
        }
        if let Some(n) = picked {
            self.opts.output = Some(n);
            self.restart();
        }
        ctx.request_repaint();
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // a demo must not overwrite the user's last session
        if self.demo.is_some() || self.rec.is_some() {
            return;
        }
        if let Some(path) = session_path() {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(path, self.shared.capture().to_json());
        }
    }
}

/// The last session's sound, next to the presets folder.
fn session_path() -> Option<std::path::PathBuf> {
    Some(presets::user_dir()?.parent()?.join("live-session.json"))
}

/// The app icon (Dock and window), decoded from the PNG built by `scripts/build-icon.sh`.
fn icon() -> egui::IconData {
    let decoder = png::Decoder::new(&include_bytes!("../../../assets/icon/icon-256.png")[..]);
    let mut reader = decoder.read_info().expect("embedded icon is a valid PNG");
    let mut rgba = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut rgba).expect("embedded icon decodes");
    assert_eq!(info.color_type, png::ColorType::Rgba, "the icon must be RGBA");
    rgba.truncate(info.buffer_size());
    egui::IconData { rgba, width: info.width, height: info.height }
}

fn main() {
    let app = App::new(parse_args());
    // a recording is the plugin's window: no device footer
    let footer = if app.rec.is_some() { 0.0 } else { 40.0 };
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([synthmorph::EDITOR_SIZE.0 as f32, synthmorph::EDITOR_SIZE.1 as f32 + footer])
            .with_min_inner_size([synthmorph::MIN_SIZE.0 as f32, synthmorph::MIN_SIZE.1 as f32 + 40.0])
            .with_title("Synthmorph")
            .with_icon(icon()),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        "Synthmorph",
        native,
        Box::new(|cc| {
            ui::theme::apply(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    ) {
        eprintln!("window error: {e}");
    }
}
