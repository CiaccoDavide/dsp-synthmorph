//! The look of Synthmorph, shared by the plugin editor and the live app: the dark
//! "darkroom" theme from Spectromorph, custom knobs, cards, presets, the output
//! spectrogram as the centrepiece, the Parts card, the selected part's Play or Mod
//! cards and an on-screen keyboard.

pub mod keyboard;
pub mod knob;
pub mod layout;
pub mod live;
pub mod fxview;
pub mod modview;
pub mod parts;
pub mod preset_bar;
pub mod random;
pub mod skins;
pub mod theme;
pub mod view;

pub use layout::{draw, ParamAccess};
pub use view::{Palette, SpectrogramView};

use crate::presets::{PartPreset, PresetBank};
use nih_plug_egui::egui::Rect;
use synth_core::{EngineInfo, MacroScale, MacroSpec};

const fn wide(id: &'static str, name: &'static str) -> MacroSpec {
    MacroSpec::new(id, name, (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("A test macro")
}

/// A pretend engine with all 16 macros, to check that the Engine card wraps and the
/// cards still fit (layout tests, and `synthmorph_live --demo … --wide-engine`).
/// It never plays: it only replaces the engine the UI shows ([`Gui::engine_override`]).
pub static WIDE_TEST_ENGINE: EngineInfo = EngineInfo {
    id: "wide-test",
    name: "Wide test",
    blurb: "A layout test: 16 macros",
    macros: &[
        wide("a", "Cutoff"),
        wide("b", "Reso"),
        wide("c", "Drive"),
        wide("d", "Env amt"),
        wide("e", "Attack"),
        wide("f", "Decay"),
        wide("g", "Shape"),
        wide("h", "Detune"),
        wide("i", "Sub"),
        wide("j", "Noise"),
        wide("k", "LFO rate"),
        wide("l", "LFO amt"),
        wide("m", "Width"),
        wide("n", "Chorus"),
        wide("o", "Tone"),
        wide("p", "Fine"),
    ],
};

/// Everything the UI remembers between frames.
#[derive(Default)]
pub struct Gui {
    pub view: SpectrogramView,
    pub presets: PresetBank,
    /// The part shown in the bottom cards (0-based).
    pub part: usize,
    pub keyboard: keyboard::KeyboardState,
    /// A part's sound, from "Copy part" (kept for this window only).
    pub clipboard: Option<PartPreset>,
    naming: Option<preset_bar::Naming>,
    /// User preset whose Delete was clicked once and awaits confirmation.
    confirm_delete: Option<usize>,
    /// Cards drawn in the last frame, by title, in points (for screenshots and tests).
    cards: Vec<(&'static str, Rect)>,
    /// Show this engine's macros instead of the part's engine ([`WIDE_TEST_ENGINE`]).
    pub engine_override: Option<&'static EngineInfo>,
    /// Open the preset menu on the next frame (demo screenshots).
    pub open_preset_menu: bool,
    /// Frames the preset menu has been open (it scrolls to the current preset in the first few,
    /// until the list's height is known).
    pub preset_menu_frames: u8,
    /// Open the Engine card's engine menu on the next frame (demo screenshots).
    pub open_engine_menu: bool,
    /// What the bottom row shows (the Play / Mod / FX switch).
    pub page: Page,
}

/// The views of the bottom card row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Page {
    /// The part's engine, voice, mix and range, and Master.
    #[default]
    Play,
    /// The part's modulation: envelopes, LFOs and the matrix.
    Mod,
    /// The master effects and the part's sends.
    Fx,
}

impl Gui {
    pub fn with_presets(presets: PresetBank) -> Self {
        Self { presets, ..Default::default() }
    }

    /// Every card drawn in the last frame, by title, in points.
    pub fn card_rects(&self) -> Vec<(&'static str, Rect)> {
        self.cards.clone()
    }
}
