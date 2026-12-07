//! Synthmorph: a multi-timbral software synthesizer. Eight parts, each with its own
//! MIDI channel and its own instrument engine, mixed to one stereo output, with the
//! output's spectrogram as the centrepiece of the UI.
//!
//! The crate is also a library: [`engine`], [`specs`], [`presets`], [`demo`] and
//! [`ui`] are reused by the `synthmorph_live` app and the `render_demos` tool.

use nih_plug::prelude::*;
use nih_plug_egui::EguiState;
use std::sync::{Arc, Mutex};
use synth_core::{Ctl, Event, Expr, Msg, Settings};

mod editor;
pub mod demo;
pub mod engine;
pub mod presets;
pub mod showcase;
pub mod specs;
pub mod ui;

pub use engine::{Column, Engine, Meters, MAX_EVENTS, ROWS};
use specs::{specs, Scale, Spec};

/// Editor window size (logical pixels).
pub const EDITOR_SIZE: (u32, u32) = (1200, 760);
/// The smallest window the UI fits, with a 16-macro engine and in the Mod view (D22, D28). The spectrogram
/// and the Parts card flex; the bottom cards don't. The live app adds its footer.
pub const MIN_SIZE: (u32, u32) = (1170, 700);

/// Size of the UI → audio note ring (on-screen keyboard, panic).
pub const UI_NOTES: usize = 256;
/// Size of the audio → UI spectrogram ring.
pub const COLUMNS: usize = 1024;

/// UI state saved with the host project, next to the parameters.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UiPersist {
    /// Name of the selected preset.
    pub preset: Option<String>,
    #[serde(default)]
    pub palette: String,
    /// The part shown in the bottom cards.
    #[serde(default)]
    pub part: usize,
    /// The spectrogram coloured by part.
    #[serde(default)]
    pub part_colours: bool,
    /// The bottom row shows the Mod cards.
    #[serde(default)]
    pub mod_view: bool,
    /// The bottom row shows the FX cards (wins over `mod_view`).
    #[serde(default)]
    pub fx_view: bool,
}

/// The persisted UI state, plus a counter bumped whenever the host restores it,
/// so an open editor knows to pick it up.
#[derive(Default)]
pub struct PersistCell {
    pub state: Mutex<UiPersist>,
    pub restored: std::sync::atomic::AtomicU32,
}

pub struct SynthParams {
    pub editor_state: Arc<EguiState>,
    /// One per entry in [`specs()`], in the same order.
    pub floats: Vec<FloatParam>,
    pub persist: Arc<PersistCell>,
}

fn float_param(s: &Spec) -> FloatParam {
    let range = match s.scale {
        Scale::Log => FloatRange::Skewed { min: s.min, max: s.max, factor: FloatRange::skew_factor(-2.0) },
        Scale::Linear | Scale::Int | Scale::Choice(_) => FloatRange::Linear { min: s.min, max: s.max },
    };
    let p = FloatParam::new(s.name, s.default, range);
    let spec = s.clone();
    if let Scale::Choice(names) = s.scale {
        p.with_step_size(1.0)
            .with_value_to_string(Arc::new(move |v| specs::choice_name(names, v).to_string()))
            .with_string_to_value(Arc::new(move |t| {
                names.iter().position(|n| n.eq_ignore_ascii_case(t.trim())).map(|i| i as f32).or_else(|| t.trim().parse().ok())
            }))
    } else {
        // the host shows `format` and reads typed text back with `parse`, so the two round-trip
        let back = s.clone();
        let p = if s.scale == Scale::Int { p.with_step_size(1.0) } else { p };
        p.with_value_to_string(Arc::new(move |v| specs::format(&spec, v)))
            .with_string_to_value(Arc::new(move |t| specs::parse(&back, t)))
    }
}

impl Default for SynthParams {
    fn default() -> Self {
        Self {
            editor_state: EguiState::from_size(EDITOR_SIZE.0, EDITOR_SIZE.1),
            floats: specs().iter().map(float_param).collect(),
            persist: Arc::new(PersistCell::default()),
        }
    }
}

impl SynthParams {
    /// The audio thread's settings, from the current (smoothed by the synth) values.
    pub fn settings(&self) -> Settings {
        specs::settings(|i| self.floats[i].value())
    }
}

// SAFETY: every ParamPtr points into `self`, which the host keeps alive inside an `Arc`
// for as long as the plugin lives, and none of the fields is ever moved or replaced.
unsafe impl Params for SynthParams {
    fn param_map(&self) -> Vec<(String, ParamPtr, String)> {
        specs().iter().zip(&self.floats).map(|(s, p)| (s.id.to_string(), p.as_ptr(), s.group.title())).collect()
    }

    fn serialize_fields(&self) -> std::collections::BTreeMap<String, String> {
        let mut m = std::collections::BTreeMap::new();
        if let Ok(s) = self.persist.state.lock() {
            if let Ok(json) = serde_json::to_string(&*s) {
                m.insert("ui".to_string(), json);
            }
        }
        m
    }

    fn deserialize_fields(&self, serialized: &std::collections::BTreeMap<String, String>) {
        let Some(ui) = serialized.get("ui").and_then(|j| serde_json::from_str::<UiPersist>(j).ok()) else { return };
        if let Ok(mut s) = self.persist.state.lock() {
            *s = ui;
        }
        self.persist.restored.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// How many samples the effects ring on after the parts stop, for the host
/// (`ProcessStatus::Tail`): none while no part sends to an effect.
pub fn tail_samples(s: &Settings, sample_rate: f32) -> u32 {
    if !s.parts.iter().any(|p| p.on && p.sends.iter().any(|&v| v > 0.0)) {
        return 0;
    }
    (synth_core::fx::tail_seconds(&s.fx, s.tempo) * sample_rate).ceil() as u32
}

/// The tempo synced LFOs follow: the host's when it gives a usable one, else the
/// Tempo param (D27).
pub fn tempo(host: Option<f64>, param: f32) -> f32 {
    match host {
        Some(bpm) if bpm.is_finite() && bpm >= 1.0 => bpm as f32,
        _ => param,
    }
}

/// The UI's end of the note ring. It is replaced when the plugin re-initializes.
pub type UiNotes = Arc<Mutex<Option<rtrb::Producer<Msg>>>>;

pub struct Synthmorph {
    params: Arc<SynthParams>,
    engine: Option<Engine>,
    meters: Arc<Meters>,
    columns_tx: Option<rtrb::Producer<Column>>,
    columns_rx: Arc<Mutex<Option<rtrb::Consumer<Column>>>>,
    notes_tx: UiNotes,
    notes_rx: Option<rtrb::Consumer<Msg>>,
    /// Host events of the current block, preallocated.
    events: Vec<Event>,
    sample_rate: f32,
}

impl Default for Synthmorph {
    fn default() -> Self {
        let (ctx, crx) = rtrb::RingBuffer::new(COLUMNS);
        let (ntx, nrx) = rtrb::RingBuffer::new(UI_NOTES);
        Self {
            params: Arc::new(SynthParams::default()),
            engine: None,
            meters: Arc::new(Meters::default()),
            columns_tx: Some(ctx),
            columns_rx: Arc::new(Mutex::new(Some(crx))),
            notes_tx: Arc::new(Mutex::new(Some(ntx))),
            notes_rx: Some(nrx),
            events: Vec::with_capacity(MAX_EVENTS),
            sample_rate: 48_000.0,
        }
    }
}

/// A host note event as a rack message, or `None` for events the rack ignores.
///
/// MIDI poly aftertouch and the CLAP / VST3 note expressions (tuning, pressure,
/// brightness) become per-note [`Msg::NoteExpr`]s, addressed by the host's note id
/// when it sends one. MIDI CC 1, CC 74 and channel pressure become [`Msg::Control`].
pub fn to_msg(event: &NoteEvent<()>) -> Option<(u32, Msg)> {
    let ctl = |timing, channel, ctl, value| (timing, Msg::Control { channel, ctl, value });
    let expr = |timing, channel, note, id, expr, value| (timing, Msg::NoteExpr { channel, note, id, expr, value });
    let m = match *event {
        NoteEvent::NoteOn { timing, voice_id, channel, note, velocity } => (timing, Msg::NoteOn { channel, note, velocity, id: voice_id }),
        NoteEvent::NoteOff { timing, channel, note, velocity, .. } => (timing, Msg::NoteOff { channel, note, velocity }),
        NoteEvent::MidiCC { timing, channel, cc: 64, value } => (timing, Msg::Sustain { channel, depth: value }),
        NoteEvent::MidiCC { timing, channel, cc: 67, value } => (timing, Msg::SoftPedal { channel, on: value >= 0.5 }),
        NoteEvent::MidiCC { timing, cc: 120 | 123, .. } => (timing, Msg::AllNotesOff),
        NoteEvent::MidiCC { timing, channel, cc: 1, value } => ctl(timing, channel, Ctl::ModWheel, value),
        NoteEvent::MidiCC { timing, channel, cc: 74, value } => ctl(timing, channel, Ctl::Brightness, value),
        NoteEvent::MidiChannelPressure { timing, channel, pressure } => ctl(timing, channel, Ctl::Pressure, pressure),
        NoteEvent::PolyPressure { timing, voice_id, channel, note, pressure } => expr(timing, channel, note, voice_id, Expr::Pressure, pressure),
        NoteEvent::PolyTuning { timing, voice_id, channel, note, tuning } => expr(timing, channel, note, voice_id, Expr::Tuning, tuning),
        NoteEvent::PolyBrightness { timing, voice_id, channel, note, brightness } => expr(timing, channel, note, voice_id, Expr::Brightness, brightness),
        NoteEvent::MidiPitchBend { timing, channel, value } => (timing, Msg::PitchBend { channel, value: value * 2.0 - 1.0 }),
        _ => return None,
    };
    Some(m)
}

impl Plugin for Synthmorph {
    const NAME: &'static str = "Synthmorph";
    const VENDOR: &'static str = "CiaccoDavide";
    const URL: &'static str = "https://github.com/CiaccoDavide/synthmorph";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(self.params.clone(), self.columns_rx.clone(), self.notes_tx.clone(), self.meters.clone())
    }

    fn initialize(&mut self, _layout: &AudioIOLayout, buffer_config: &BufferConfig, _context: &mut impl InitContext<Self>) -> bool {
        // The rings' audio ends move into the first engine. A re-initialized engine gets
        // fresh rings, and the editor's ends are swapped for the new ones.
        let columns = self.columns_tx.take().unwrap_or_else(|| {
            let (tx, rx) = rtrb::RingBuffer::new(COLUMNS);
            if let Ok(mut slot) = self.columns_rx.lock() {
                *slot = Some(rx);
            }
            tx
        });
        let notes = self.notes_rx.take().unwrap_or_else(|| {
            let (tx, rx) = rtrb::RingBuffer::new(UI_NOTES);
            if let Ok(mut slot) = self.notes_tx.lock() {
                *slot = Some(tx);
            }
            rx
        });
        self.sample_rate = buffer_config.sample_rate;
        self.engine = Some(Engine::new(
            buffer_config.sample_rate,
            buffer_config.max_buffer_size as usize,
            Some(columns),
            self.meters.clone(),
            Some(notes),
        ));
        true
    }

    fn reset(&mut self) {
        if let Some(e) = &mut self.engine {
            e.reset();
        }
    }

    fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, context: &mut impl ProcessContext<Self>) -> ProcessStatus {
        self.events.clear();
        while let Some(event) = context.next_event() {
            if let Some((time, msg)) = to_msg(&event) {
                if self.events.len() < self.events.capacity() {
                    self.events.push(Event::new(time, msg));
                }
            }
        }
        let Some(engine) = &mut self.engine else { return ProcessStatus::Normal };
        let mut settings = self.params.settings();
        settings.tempo = tempo(context.transport().tempo, settings.tempo);
        let channels = buffer.as_slice();
        if let [l, r, ..] = channels {
            engine.process(&self.events, l, r, &settings, self.params.editor_state.is_open());
        }
        match tail_samples(&settings, self.sample_rate) {
            0 => ProcessStatus::Normal,
            n => ProcessStatus::Tail(n),
        }
    }
}

impl ClapPlugin for Synthmorph {
    const CLAP_ID: &'static str = "com.ciaccodavide.synthmorph";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("A multi-timbral, multi-engine software synthesizer");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::Instrument, ClapFeature::Synthesizer, ClapFeature::Stereo];
}

impl Vst3Plugin for Synthmorph {
    const VST3_CLASS_ID: [u8; 16] = *b"SynthmorphCDav..";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

nih_export_clap!(Synthmorph);
nih_export_vst3!(Synthmorph);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_state_survives_a_project_save_and_load() {
        let a = SynthParams::default();
        *a.persist.state.lock().unwrap() = UiPersist { preset: Some("Soft Organ".into()), palette: "Aurora".into(), part: 3, part_colours: true, mod_view: false, fx_view: true };
        let saved = a.serialize_fields();
        let b = SynthParams::default();
        b.deserialize_fields(&saved);
        assert_eq!(*b.persist.state.lock().unwrap(), *a.persist.state.lock().unwrap());
        assert_eq!(b.persist.restored.load(std::sync::atomic::Ordering::Relaxed), 1);
    }

    #[test]
    fn param_ids_are_unique_and_match_the_table() {
        let p = SynthParams::default();
        let ids: Vec<String> = p.param_map().into_iter().map(|(id, _, _)| id).collect();
        let mut sorted = ids.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), ids.len());
        assert!(ids.iter().zip(specs()).all(|(a, s)| a == s.id));
    }

    #[test]
    fn host_midi_becomes_rack_messages() {
        let on = NoteEvent::NoteOn { timing: 7, voice_id: Some(42), channel: 2, note: 60, velocity: 0.5 };
        assert_eq!(to_msg(&on), Some((7, Msg::NoteOn { channel: 2, note: 60, velocity: 0.5, id: Some(42) })), "the host's note id is kept");
        let pedal = NoteEvent::MidiCC { timing: 0, channel: 0, cc: 64, value: 1.0 };
        assert_eq!(to_msg(&pedal), Some((0, Msg::sustain(0, true))));
        let half = NoteEvent::MidiCC { timing: 0, channel: 0, cc: 64, value: 0.4 };
        assert_eq!(to_msg(&half), Some((0, Msg::Sustain { channel: 0, depth: 0.4 })), "half-pedalling keeps its depth");
        let off = NoteEvent::NoteOff { timing: 3, voice_id: None, channel: 0, note: 60, velocity: 0.9 };
        assert_eq!(to_msg(&off), Some((3, Msg::NoteOff { channel: 0, note: 60, velocity: 0.9 })), "the release speed is kept");
        let soft = NoteEvent::MidiCC { timing: 0, channel: 1, cc: 67, value: 0.8 };
        assert_eq!(to_msg(&soft), Some((0, Msg::SoftPedal { channel: 1, on: true })));
        let bend = NoteEvent::MidiPitchBend { timing: 3, channel: 1, value: 1.0 };
        assert_eq!(to_msg(&bend), Some((3, Msg::PitchBend { channel: 1, value: 1.0 })));
        let panic = NoteEvent::MidiCC { timing: 0, channel: 5, cc: 123, value: 0.0 };
        assert_eq!(to_msg(&panic), Some((0, Msg::AllNotesOff)));
    }

    #[test]
    fn controllers_and_note_expressions_become_rack_messages() {
        let wheel = NoteEvent::MidiCC { timing: 1, channel: 3, cc: 1, value: 0.25 };
        assert_eq!(to_msg(&wheel), Some((1, Msg::Control { channel: 3, ctl: Ctl::ModWheel, value: 0.25 })));
        let timbre = NoteEvent::MidiCC { timing: 0, channel: 4, cc: 74, value: 0.5 };
        assert_eq!(to_msg(&timbre), Some((0, Msg::Control { channel: 4, ctl: Ctl::Brightness, value: 0.5 })));
        let at = NoteEvent::MidiChannelPressure { timing: 2, channel: 1, pressure: 0.75 };
        assert_eq!(to_msg(&at), Some((2, Msg::Control { channel: 1, ctl: Ctl::Pressure, value: 0.75 })));
        let poly = NoteEvent::PolyPressure { timing: 5, voice_id: None, channel: 0, note: 61, pressure: 0.5 };
        assert_eq!(to_msg(&poly), Some((5, Msg::NoteExpr { channel: 0, note: 61, id: None, expr: Expr::Pressure, value: 0.5 })));
        let tune = NoteEvent::PolyTuning { timing: 6, voice_id: Some(9), channel: 0, note: 61, tuning: -0.5 };
        assert_eq!(to_msg(&tune), Some((6, Msg::NoteExpr { channel: 0, note: 61, id: Some(9), expr: Expr::Tuning, value: -0.5 })));
        let bright = NoteEvent::PolyBrightness { timing: 7, voice_id: Some(9), channel: 0, note: 61, brightness: 0.1 };
        assert_eq!(to_msg(&bright), Some((7, Msg::NoteExpr { channel: 0, note: 61, id: Some(9), expr: Expr::Brightness, value: 0.1 })));
    }

    #[test]
    fn default_settings_play_part_one_only() {
        let s = SynthParams::default().settings();
        assert!(s.parts[0].on);
        assert!(s.parts[1..].iter().all(|p| !p.on));
    }

    #[test]
    fn effect_tails_keep_the_plugin_alive_for_the_longest_one() {
        let mut s = Settings::default();
        assert_eq!(tail_samples(&s, 48_000.0), 0, "nothing is sent: no tail");
        s.parts[0].sends[2] = 0.5;
        s.fx.chorus.on = false;
        s.fx.delay.on = false;
        s.fx.reverb.decay = 3.0;
        s.fx.reverb.predelay = 0.0;
        let t = tail_samples(&s, 48_000.0);
        assert!((144_000..160_000).contains(&t), "a 3 s reverb: {t} samples");
        s.fx.delay.on = true;
        assert!(tail_samples(&s, 48_000.0) > t, "the delay adds its repeats");
        s.parts[0].on = false;
        assert_eq!(tail_samples(&s, 48_000.0), 0, "an off part sends nothing");
    }

    #[test]
    fn synced_lfos_follow_the_host_tempo_else_the_tempo_param() {
        assert_eq!(tempo(Some(93.5), 120.0), 93.5);
        assert_eq!(tempo(None, 128.0), 128.0);
        assert_eq!(tempo(Some(f64::NAN), 128.0), 128.0);
        assert_eq!(tempo(Some(0.0), 128.0), 128.0);
    }
}
