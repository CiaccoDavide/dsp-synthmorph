//! Every instrument engine, and the bank each part keeps of all of them.
//!
//! To add an engine (see `.claude/skills/add-instrument-engine`):
//! 1. a module here implementing [`Instrument`] with a static [`EngineInfo`];
//! 2. a variant in [`EngineKind`] (append only: the index is a parameter value);
//! 3. a field in [`EngineBank`] and its arms in `get` / `info`.

use crate::engine::{EngineInfo, Instrument, MACROS};

pub mod acid;
pub mod analog;
pub mod chorale;
pub mod clav;
pub mod chorale_formants;
pub mod drums;
pub mod epiano;
pub mod fm;
pub mod glyph;
pub mod glyph_data;
pub mod harpsi;
pub mod hollow;
pub mod hollow_modes;
pub mod orbit;
pub mod pd;
pub mod piano;
pub mod organ;
pub mod pluck;
pub mod prism;
pub mod sine;
pub mod strings;
pub mod swarm;
pub mod vector;
pub mod vibes;
pub mod wavetable;
pub mod wind;
pub mod bowed;
pub mod chip;
pub mod granular;
pub mod granular_tables;
pub mod speech;
pub mod speech_words;
pub mod sitar;
pub mod reed;
pub mod undertow;
pub mod fern_math;
pub mod fern;
pub mod ratchet;
pub mod bounce;
pub mod life_rule;
pub mod life;
pub mod mesh_tuning;
pub mod mesh;
pub mod sympathy;
pub mod huddle;
pub mod shard;
pub mod drip;
pub mod haze;
pub mod spiral;
pub mod helix;
pub mod bloom;
pub mod just;
pub mod cicada;
pub mod corona;
pub mod walnut;
pub mod ivory;
pub mod ivory_body;
pub mod rust;
pub mod squall;
pub mod sync;
pub mod theremin;
pub mod west;

/// The engines, in parameter order. Append only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EngineKind {
    #[default]
    Sine,
    Analog,
    Fm,
    Pluck,
    Prism,
    Glyph,
    Organ,
    Acid,
    Chorale,
    Epiano,
    Drums,
    Hollow,
    Swarm,
    Orbit,
    Strings,
    Wavetable,
    Pd,
    Vector,
    Piano,
    Clav,
    Harpsi,
    Vibes,
    Wind,
    Bowed,
    West,
    Sync,
    Granular,
    Chip,
    Speech,
    Theremin,
    Sitar,
    Reed,
    Undertow,
    Fern,
    Ratchet,
    Bounce,
    Life,
    Mesh,
    Sympathy,
    Squall,
    Rust,
    Huddle,
    Shard,
    Drip,
    Haze,
    Spiral,
    Helix,
    Bloom,
    Just,
    Cicada,
    Corona,
    Ivory,
    Walnut,
}

impl EngineKind {
    pub const ALL: [EngineKind; 53] = [EngineKind::Sine, EngineKind::Analog, EngineKind::Fm, EngineKind::Pluck, EngineKind::Prism, EngineKind::Glyph, EngineKind::Organ, EngineKind::Acid, EngineKind::Chorale, EngineKind::Epiano, EngineKind::Drums, EngineKind::Hollow, EngineKind::Swarm, EngineKind::Orbit, EngineKind::Strings, EngineKind::Wavetable, EngineKind::Pd, EngineKind::Vector, EngineKind::Piano, EngineKind::Clav, EngineKind::Harpsi, EngineKind::Vibes, EngineKind::Wind, EngineKind::Bowed, EngineKind::West, EngineKind::Sync, EngineKind::Granular, EngineKind::Chip, EngineKind::Speech, EngineKind::Theremin, EngineKind::Sitar, EngineKind::Reed, EngineKind::Undertow, EngineKind::Fern, EngineKind::Ratchet, EngineKind::Bounce, EngineKind::Life, EngineKind::Mesh, EngineKind::Sympathy, EngineKind::Squall, EngineKind::Rust, EngineKind::Huddle, EngineKind::Shard, EngineKind::Drip, EngineKind::Haze, EngineKind::Spiral, EngineKind::Helix, EngineKind::Bloom, EngineKind::Just, EngineKind::Cicada, EngineKind::Corona, EngineKind::Ivory, EngineKind::Walnut];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(i: usize) -> Self {
        Self::ALL[i.min(Self::ALL.len() - 1)]
    }

    pub fn info(self) -> &'static EngineInfo {
        match self {
            EngineKind::Sine => &sine::INFO,
            EngineKind::Analog => &analog::INFO,
            EngineKind::Fm => &fm::INFO,
            EngineKind::Pluck => &pluck::INFO,
            EngineKind::Prism => &prism::INFO,
            EngineKind::Glyph => &glyph::INFO,
            EngineKind::Organ => &organ::INFO,
            EngineKind::Acid => &acid::INFO,
            EngineKind::Chorale => &chorale::INFO,
            EngineKind::Epiano => &epiano::INFO,
            EngineKind::Drums => &drums::INFO,
            EngineKind::Hollow => &hollow::INFO,
            EngineKind::Swarm => &swarm::INFO,
            EngineKind::Orbit => &orbit::INFO,
            EngineKind::Strings => &strings::INFO,
            EngineKind::Wavetable => &wavetable::INFO,
            EngineKind::Pd => &pd::INFO,
            EngineKind::Vector => &vector::INFO,
            EngineKind::Piano => &piano::INFO,
            EngineKind::Clav => &clav::INFO,
            EngineKind::Harpsi => &harpsi::INFO,
            EngineKind::Vibes => &vibes::INFO,
            EngineKind::Wind => &wind::INFO,
            EngineKind::Bowed => &bowed::INFO,
            EngineKind::West => &west::INFO,
            EngineKind::Sync => &sync::INFO,
            EngineKind::Granular => &granular::INFO,
            EngineKind::Chip => &chip::INFO,
            EngineKind::Speech => &speech::INFO,
            EngineKind::Theremin => &theremin::INFO,
            EngineKind::Sitar => &sitar::INFO,
            EngineKind::Reed => &reed::INFO,
            EngineKind::Undertow => &undertow::INFO,
            EngineKind::Fern => &fern::INFO,
            EngineKind::Ratchet => &ratchet::INFO,
            EngineKind::Bounce => &bounce::INFO,
            EngineKind::Life => &life::INFO,
            EngineKind::Mesh => &mesh::INFO,
            EngineKind::Sympathy => &sympathy::INFO,
            EngineKind::Squall => &squall::INFO,
            EngineKind::Rust => &rust::INFO,
            EngineKind::Huddle => &huddle::INFO,
            EngineKind::Shard => &shard::INFO,
            EngineKind::Drip => &drip::INFO,
            EngineKind::Haze => &haze::INFO,
            EngineKind::Spiral => &spiral::INFO,
            EngineKind::Helix => &helix::INFO,
            EngineKind::Bloom => &bloom::INFO,
            EngineKind::Just => &just::INFO,
            EngineKind::Cicada => &cicada::INFO,
            EngineKind::Corona => &corona::INFO,
            EngineKind::Ivory => &ivory::INFO,
            EngineKind::Walnut => &walnut::INFO,
        }
    }

    /// An engine still being built in milestones (D93): it renders, and every test
    /// that loops over [`ALL`](Self::ALL) covers it, but the engine picker, the README
    /// and the gallery leave it out until it is finished. None is, now: Ivory was, until
    /// its last milestone.
    pub fn hidden(self) -> bool {
        const HIDDEN: &[EngineKind] = &[];
        HIDDEN.contains(&self)
    }

    /// The engine's macro defaults, normalized; unused macros sit at 0.
    pub fn default_macros(self) -> [f32; MACROS] {
        let mut m = [0.0; MACROS];
        for (v, spec) in m.iter_mut().zip(self.info().macros) {
            *v = spec.default_norm();
        }
        m
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.info().id == id)
    }
}

/// One of every engine, preallocated, so switching a part's engine never allocates.
pub struct EngineBank {
    sine: sine::Sine,
    analog: analog::Analog,
    fm: fm::Fm,
    pluck: pluck::Strand,
    prism: prism::Prism,
    glyph: glyph::Glyph,
    organ: organ::Organ,
    acid: acid::Acid,
    chorale: chorale::Chorale,
    epiano: epiano::Epiano,
    drums: drums::Drums,
    hollow: hollow::Hollow,
    swarm: swarm::Swarm,
    orbit: orbit::Orbit,
    strings: strings::Velvet,
    wavetable: wavetable::Scan,
    pd: pd::Kink,
    vector: vector::Compass,
    piano: piano::Hammer,
    clav: clav::Snap,
    harpsi: harpsi::Quill,
    vibes: vibes::Vibe,
    wind: wind::Breath,
    bowed: bowed::Bow,
    west: west::Fold,
    sync: sync::Rip,
    granular: granular::Grainer,
    chip: chip::Pixel,
    speech: speech::Lexi,
    theremin: theremin::Ether,
    sitar: sitar::Jawari,
    reed: reed::Bellows,
    undertow: undertow::Undertow,
    fern: fern::Fern,
    ratchet: ratchet::Ratchet,
    bounce: bounce::Bounce,
    life: life::Life,
    mesh: mesh::Mesh,
    sympathy: sympathy::Sympathy,
    squall: squall::Squall,
    rust: rust::Rust,
    huddle: huddle::Huddle,
    shard: shard::Shard,
    drip: drip::Drip,
    haze: haze::Haze,
    spiral: spiral::Spiral,
    helix: helix::Helix,
    bloom: bloom::Bloom,
    just: just::Just,
    cicada: cicada::Cicada,
    corona: corona::Corona,
    ivory: ivory::Ivory,
    walnut: walnut::Walnut,
}

impl EngineBank {
    pub fn new(sample_rate: f32, max_block: usize) -> Self {
        let mut b = Self { sine: sine::Sine::default(), analog: analog::Analog::default(), fm: fm::Fm::default(), pluck: pluck::Strand::default(),
            prism: prism::Prism::default(),
            glyph: glyph::Glyph::default(),
            organ: organ::Organ::default(),
            acid: acid::Acid::default(),
            chorale: chorale::Chorale::default(),
            epiano: epiano::Epiano::default(),
            drums: drums::Drums::default(),
            hollow: hollow::Hollow::default(),
            swarm: swarm::Swarm::default(),
            orbit: orbit::Orbit::default(),
            strings: strings::Velvet::default(),
            wavetable: wavetable::Scan::default(),
            pd: pd::Kink::default(),
            vector: vector::Compass::default(),
            piano: piano::Hammer::default(),
            clav: clav::Snap::default(),
            harpsi: harpsi::Quill::default(),
            vibes: vibes::Vibe::default(),
            wind: wind::Breath::default(),
            bowed: bowed::Bow::default(),
            west: west::Fold::default(),
            sync: sync::Rip::default(),
            granular: granular::Grainer::default(),
            chip: chip::Pixel::default(),
            speech: speech::Lexi::default(),
            theremin: theremin::Ether::default(),
            sitar: sitar::Jawari::default(),
            reed: reed::Bellows::default(),
            undertow: undertow::Undertow::default(),
            fern: fern::Fern::default(),
            ratchet: ratchet::Ratchet::default(),
            bounce: bounce::Bounce::default(),
            life: life::Life::default(),
            mesh: mesh::Mesh::default(),
            sympathy: sympathy::Sympathy::default(),
            squall: squall::Squall::default(),
            rust: rust::Rust::default(),
            huddle: huddle::Huddle::default(),
            shard: shard::Shard::default(),
            drip: drip::Drip::default(),
            haze: haze::Haze::default(),
            spiral: spiral::Spiral::default(),
            helix: helix::Helix::default(),
            bloom: bloom::Bloom::default(),
            just: just::Just::default(),
            cicada: cicada::Cicada::default(),
            corona: corona::Corona::default(),
            ivory: ivory::Ivory::default(),
            walnut: walnut::Walnut::default(),
        };
        b.reset(sample_rate, max_block);
        b
    }

    pub fn reset(&mut self, sample_rate: f32, max_block: usize) {
        for k in EngineKind::ALL {
            self.get(k).reset(sample_rate, max_block);
        }
    }

    pub fn get(&mut self, kind: EngineKind) -> &mut dyn Instrument {
        match kind {
            EngineKind::Sine => &mut self.sine,
            EngineKind::Analog => &mut self.analog,
            EngineKind::Fm => &mut self.fm,
            EngineKind::Pluck => &mut self.pluck,
            EngineKind::Prism => &mut self.prism,
            EngineKind::Glyph => &mut self.glyph,
            EngineKind::Organ => &mut self.organ,
            EngineKind::Acid => &mut self.acid,
            EngineKind::Chorale => &mut self.chorale,
            EngineKind::Epiano => &mut self.epiano,
            EngineKind::Drums => &mut self.drums,
            EngineKind::Hollow => &mut self.hollow,
            EngineKind::Swarm => &mut self.swarm,
            EngineKind::Orbit => &mut self.orbit,
            EngineKind::Strings => &mut self.strings,
            EngineKind::Wavetable => &mut self.wavetable,
            EngineKind::Pd => &mut self.pd,
            EngineKind::Vector => &mut self.vector,
            EngineKind::Piano => &mut self.piano,
            EngineKind::Clav => &mut self.clav,
            EngineKind::Harpsi => &mut self.harpsi,
            EngineKind::Vibes => &mut self.vibes,
            EngineKind::Wind => &mut self.wind,
            EngineKind::Bowed => &mut self.bowed,
            EngineKind::West => &mut self.west,
            EngineKind::Sync => &mut self.sync,
            EngineKind::Granular => &mut self.granular,
            EngineKind::Chip => &mut self.chip,
            EngineKind::Speech => &mut self.speech,
            EngineKind::Theremin => &mut self.theremin,
            EngineKind::Sitar => &mut self.sitar,
            EngineKind::Reed => &mut self.reed,
            EngineKind::Undertow => &mut self.undertow,
            EngineKind::Fern => &mut self.fern,
            EngineKind::Ratchet => &mut self.ratchet,
            EngineKind::Bounce => &mut self.bounce,
            EngineKind::Life => &mut self.life,
            EngineKind::Mesh => &mut self.mesh,
            EngineKind::Sympathy => &mut self.sympathy,
            EngineKind::Squall => &mut self.squall,
            EngineKind::Rust => &mut self.rust,
            EngineKind::Huddle => &mut self.huddle,
            EngineKind::Shard => &mut self.shard,
            EngineKind::Drip => &mut self.drip,
            EngineKind::Haze => &mut self.haze,
            EngineKind::Spiral => &mut self.spiral,
            EngineKind::Helix => &mut self.helix,
            EngineKind::Bloom => &mut self.bloom,
            EngineKind::Just => &mut self.just,
            EngineKind::Cicada => &mut self.cicada,
            EngineKind::Corona => &mut self.corona,
            EngineKind::Ivory => &mut self.ivory,
            EngineKind::Walnut => &mut self.walnut,
        }
    }

    /// The same, read-only (for `scope`).
    pub fn get_ref(&self, kind: EngineKind) -> &dyn Instrument {
        match kind {
            EngineKind::Sine => &self.sine,
            EngineKind::Analog => &self.analog,
            EngineKind::Fm => &self.fm,
            EngineKind::Pluck => &self.pluck,
            EngineKind::Prism => &self.prism,
            EngineKind::Glyph => &self.glyph,
            EngineKind::Organ => &self.organ,
            EngineKind::Acid => &self.acid,
            EngineKind::Chorale => &self.chorale,
            EngineKind::Epiano => &self.epiano,
            EngineKind::Drums => &self.drums,
            EngineKind::Hollow => &self.hollow,
            EngineKind::Swarm => &self.swarm,
            EngineKind::Orbit => &self.orbit,
            EngineKind::Strings => &self.strings,
            EngineKind::Wavetable => &self.wavetable,
            EngineKind::Pd => &self.pd,
            EngineKind::Vector => &self.vector,
            EngineKind::Piano => &self.piano,
            EngineKind::Clav => &self.clav,
            EngineKind::Harpsi => &self.harpsi,
            EngineKind::Vibes => &self.vibes,
            EngineKind::Wind => &self.wind,
            EngineKind::Bowed => &self.bowed,
            EngineKind::West => &self.west,
            EngineKind::Sync => &self.sync,
            EngineKind::Granular => &self.granular,
            EngineKind::Chip => &self.chip,
            EngineKind::Speech => &self.speech,
            EngineKind::Theremin => &self.theremin,
            EngineKind::Sitar => &self.sitar,
            EngineKind::Reed => &self.reed,
            EngineKind::Undertow => &self.undertow,
            EngineKind::Fern => &self.fern,
            EngineKind::Ratchet => &self.ratchet,
            EngineKind::Bounce => &self.bounce,
            EngineKind::Life => &self.life,
            EngineKind::Mesh => &self.mesh,
            EngineKind::Sympathy => &self.sympathy,
            EngineKind::Squall => &self.squall,
            EngineKind::Rust => &self.rust,
            EngineKind::Huddle => &self.huddle,
            EngineKind::Shard => &self.shard,
            EngineKind::Drip => &self.drip,
            EngineKind::Haze => &self.haze,
            EngineKind::Spiral => &self.spiral,
            EngineKind::Helix => &self.helix,
            EngineKind::Bloom => &self.bloom,
            EngineKind::Just => &self.just,
            EngineKind::Cicada => &self.cicada,
            EngineKind::Corona => &self.corona,
            EngineKind::Ivory => &self.ivory,
            EngineKind::Walnut => &self.walnut,
        }
    }
}
