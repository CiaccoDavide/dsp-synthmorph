//! Plugin editor: the shared Synthmorph UI, with parameters read and written through nih-plug.
//!
//! The UI works in the spec table's normalized units (`specs::to_norm`), which differ
//! from nih-plug's for log parameters, so values cross the seam as plain values.

use crate::specs::{self, specs};
use crate::ui::{self, Gui, Page, Palette, ParamAccess};
use crate::{Column, Meters, SynthParams, UiNotes, UiPersist};
use nih_plug::prelude::*;
use nih_plug_egui::create_egui_editor;
use std::sync::{Arc, Mutex};
use synth_core::Msg;

struct UiState {
    rx: Arc<Mutex<Option<rtrb::Consumer<Column>>>>,
    gui: Gui,
    /// The host-restore counter last applied (`None`: never, so apply on the first frame).
    restored: Option<u32>,
}

struct PluginAccess<'a> {
    params: &'a SynthParams,
    setter: &'a ParamSetter<'a>,
    notes: &'a UiNotes,
    meters: &'a Meters,
}

impl ParamAccess for PluginAccess<'_> {
    fn norm(&self, i: usize) -> f32 {
        specs::to_norm(&specs()[i], self.params.floats[i].unmodulated_plain_value())
    }
    fn default_norm(&self, i: usize) -> f32 {
        specs::to_norm(&specs()[i], specs()[i].default)
    }
    fn begin(&self, i: usize) {
        self.setter.begin_set_parameter(&self.params.floats[i]);
    }
    fn set_norm(&self, i: usize, v: f32) {
        self.setter.set_parameter(&self.params.floats[i], specs::from_norm(&specs()[i], v));
    }
    fn end(&self, i: usize) {
        self.setter.end_set_parameter(&self.params.floats[i]);
    }
    fn meters(&self) -> &Meters {
        self.meters
    }
    fn send(&self, msg: Msg) {
        if let Ok(mut tx) = self.notes.lock() {
            if let Some(tx) = tx.as_mut() {
                let _ = tx.push(msg);
            }
        }
    }
}

/// Bring the UI in line with state the host restored (preset name, palette, part, part colours).
fn restore(gui: &mut Gui, ui: &UiPersist) {
    if let Some(pal) = Palette::ALL.into_iter().find(|p| p.name() == ui.palette) {
        gui.view.set_palette(pal);
    }
    gui.presets.current = ui.preset.as_deref().and_then(|n| gui.presets.find_by_name(n));
    gui.part = ui.part.min(synth_core::PARTS - 1);
    gui.view.part_colours = ui.part_colours;
    gui.page = if ui.fx_view {
        Page::Fx
    } else if ui.mod_view {
        Page::Mod
    } else {
        Page::Play
    };
}

/// What the UI wants saved with the project.
fn persisted(gui: &Gui) -> UiPersist {
    UiPersist { preset: gui.presets.selected().map(|p| p.name.clone()), palette: gui.view.palette().name().to_string(), part: gui.part, part_colours: gui.view.part_colours, mod_view: gui.page == Page::Mod, fx_view: gui.page == Page::Fx }
}

pub fn create(params: Arc<SynthParams>, rx: Arc<Mutex<Option<rtrb::Consumer<Column>>>>, notes: UiNotes, meters: Arc<Meters>) -> Option<Box<dyn Editor>> {
    let state = UiState { rx, gui: Gui::default(), restored: None };
    create_egui_editor(
        params.editor_state.clone(),
        state,
        |ctx, _| ui::theme::apply(ctx),
        move |ctx, setter, st| {
            if let Ok(mut guard) = st.rx.lock() {
                if let Some(rx) = guard.as_mut() {
                    while let Ok(col) = rx.pop() {
                        st.gui.view.push(&col);
                    }
                }
            }
            let persist = &params.persist;
            let generation = persist.restored.load(std::sync::atomic::Ordering::Relaxed);
            if st.restored != Some(generation) {
                if let Ok(saved) = persist.state.lock() {
                    restore(&mut st.gui, &saved);
                }
                st.restored = Some(generation);
            }
            let acc = PluginAccess { params: &params, setter, notes: &notes, meters: &meters };
            ui::draw(ctx, &acc, &mut st.gui, None);
            let now = persisted(&st.gui);
            if let Ok(mut saved) = persist.state.lock() {
                if *saved != now {
                    *saved = now;
                }
            }
            ctx.request_repaint();
        },
    )
}
