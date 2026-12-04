//! The look of Synthmorph, shared by the plugin editor and the live app: the dark
//! "darkroom" theme from Spectromorph, custom knobs, cards, presets, the output
//! spectrogram as the centrepiece, the Parts card and an on-screen keyboard.

pub mod keyboard;
pub mod knob;
pub mod layout;
pub mod parts;
pub mod preset_bar;
pub mod theme;
pub mod view;

pub use layout::{draw, ParamAccess};
pub use view::{Palette, SpectrogramView};

use crate::presets::PresetBank;
use nih_plug_egui::egui::Rect;

/// Everything the UI remembers between frames.
#[derive(Default)]
pub struct Gui {
    pub view: SpectrogramView,
    pub presets: PresetBank,
    /// The part shown in the bottom cards (0-based).
    pub part: usize,
    pub keyboard: keyboard::KeyboardState,
    naming: Option<preset_bar::Naming>,
    /// User preset whose Delete was clicked once and awaits confirmation.
    confirm_delete: Option<usize>,
    /// Cards drawn in the last frame, by title, in points (for screenshots and tests).
    cards: Vec<(&'static str, Rect)>,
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
