//! State shared between the UI, MIDI and audio threads. Parameters are atomics
//! (lock-free); notes go through a ring whose producer sits behind a mutex that
//! only the UI and MIDI threads touch (never the audio thread).

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use synth_core::{Msg, Settings};
use synthmorph::presets::Preset;
use synthmorph::specs::{self, specs};
use synthmorph::Meters;

pub struct AtomicF32(AtomicU32);
impl AtomicF32 {
    pub fn new(v: f32) -> Self {
        Self(AtomicU32::new(v.to_bits()))
    }
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
    pub fn set(&self, v: f32) {
        self.0.store(v.to_bits(), Relaxed)
    }
}

pub struct Shared {
    /// Plain values, in `specs()` order.
    pub values: Vec<AtomicF32>,
    pub meters: Arc<Meters>,
    /// The audio thread's end is in the running engine; this is the other end.
    pub notes: Mutex<Option<rtrb::Producer<Msg>>>,
    // stats written by the audio thread
    pub dsp_load: AtomicF32,
    pub underruns: AtomicU64,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            values: specs().iter().map(|s| AtomicF32::new(s.default)).collect(),
            meters: Arc::new(Meters::default()),
            notes: Mutex::new(None),
            dsp_load: AtomicF32::new(0.0),
            underruns: AtomicU64::new(0),
        }
    }
}

impl Shared {
    /// Send a note (or panic) to the engine. Dropped if the ring is full or no engine runs.
    pub fn send(&self, msg: Msg) {
        if let Ok(mut tx) = self.notes.lock() {
            if let Some(tx) = tx.as_mut() {
                let _ = tx.push(msg);
            }
        }
    }

    /// A fresh note ring: the consumer goes to a new engine.
    pub fn new_ring(&self) -> rtrb::Consumer<Msg> {
        let (tx, rx) = rtrb::RingBuffer::new(synthmorph::UI_NOTES);
        if let Ok(mut slot) = self.notes.lock() {
            *slot = Some(tx);
        }
        rx
    }

    /// Load a whole sound.
    pub fn load(&self, p: &Preset) {
        for (v, &x) in self.values.iter().zip(&p.values) {
            v.set(x);
        }
    }

    /// The current sound.
    pub fn capture(&self) -> Preset {
        let mut p = Preset::init("Last session");
        for (i, v) in self.values.iter().enumerate() {
            p.values[i] = v.get();
        }
        p
    }

    pub fn settings(&self) -> Settings {
        specs::settings(|i| self.values[i].get())
    }
}
