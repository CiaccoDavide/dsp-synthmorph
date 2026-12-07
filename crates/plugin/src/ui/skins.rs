//! Every engine's own look on its Engine card (D53): the card's fill, ornaments, text
//! colours, knob style and, for the new ideas, a live backdrop (D54). The classic
//! designs recall the instruments they are in the spirit of (colours, materials, knob
//! caps) with no names, logos or copied panels; the new ideas are fictional.
//!
//! Only the Engine card is skinned: the spectrogram, Parts and the other cards keep the
//! shared theme, and the card keeps the part's colour in its title dot and a thin edge.

use super::theme;
use nih_plug_egui::egui::Color32;
use synth_core::EngineKind;

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// The card's background.
#[derive(Clone, Copy, Debug)]
pub enum Fill {
    Solid(Color32),
    /// Top to bottom.
    Gradient(Color32, Color32),
}

impl Fill {
    /// Both ends (the same colour twice for a solid fill).
    pub fn stops(self) -> [Color32; 2] {
        match self {
            Fill::Solid(c) => [c, c],
            Fill::Gradient(a, b) => [a, b],
        }
    }
}

/// The shape of a knob's cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    /// The shared look: a lit round face.
    Round,
    /// A wide skirt with ticks round a small cap (70s monosynths).
    Skirted,
    /// A pointed "chicken-head" over a round skirt (amps, old radios).
    Chicken,
    /// A flat, squared cap (80s digital).
    Flat,
    /// No body: a glowing ring and a dot.
    Ring,
    /// A square, pixel-drawn cap.
    Pixel,
}

#[derive(Clone, Copy, Debug)]
pub struct KnobStyle {
    pub cap: Cap,
    pub body: Color32,
    pub rim: Color32,
    pub pointer: Color32,
    pub track: Color32,
    /// Cap colours by macro index (drawbars, drum-machine rows); empty for `body`.
    pub caps: &'static [Color32],
    /// The value arc takes the knob's cap colour instead of the skin's accent.
    pub arc_from_cap: bool,
}

impl KnobStyle {
    /// The cap colour of macro `i`.
    pub fn cap_color(&self, i: usize) -> Color32 {
        self.caps.get(i).copied().unwrap_or(self.body)
    }
}

/// Decoration drawn on the card, under the knobs.
#[derive(Clone, Copy, Debug)]
pub enum Ornament {
    /// Wooden end cheeks on both sides.
    WoodCheeks,
    /// A screw in each corner.
    Screws,
    /// A band across the card, `y` px from the top (negative: from the bottom).
    Stripe { color: Color32, y: f32, h: f32 },
    /// Faint horizontal grain (wood, brushed metal).
    Grain(Color32),
    /// A fine crosshatch (tolex).
    Tolex,
    /// A pixel grid.
    Grid(Color32),
    /// Faint horizontal scanlines.
    Scanlines,
    /// A scatter of tiny stars.
    Stars,
    /// A rosette of rings beside the engine picker (a guitar's sound hole).
    SoundHole(Color32),
    /// A thin spectrum line under the title.
    Rainbow,
}

/// A live backdrop drawn from the engine's state (D54).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Live {
    /// Partial levels as spectral bars (Prism).
    Bars,
    /// The picture column lighting a pixel grid (Glyph).
    Pixels,
    /// The formant peaks as a curve (Chorale).
    Formants,
    /// Mode energies as ringing bars, tinted by material (Hollow).
    Modes,
    /// Birds as dots in pitch × pan (Swarm).
    Birds,
    /// The attractor's trail (Orbit).
    Trail,
    /// The wave over one period, its foam and backwash, and where the note is (Undertow).
    Surf,
    /// One cycle of the waveform, drawn from its partials (Fern).
    Cycle,
    /// Each sounding note as a ring of its pattern's steps, the hits lit and a hand on
    /// the current step (Ratchet).
    Wheels,
    /// The newest note's balls rising and falling over the surface, which flashes where
    /// they land (Bounce).
    Balls,
    /// The automaton's recent rows as a grid of cells, time across and cells up (Life).
    Cells,
    /// The sheet's surface as a wire mesh lifted by its displacement, with the Hit and
    /// Listen points marked (Mesh).
    Sheet,
    /// Each held note as a column of its partials, lit by level, with glowing lines
    /// between partials that ring each other (Sympathy).
    Links,
    /// Raindrops landing by harmonic and pan, the wind as a swelling line, and a flash
    /// when thunder strikes (Squall).
    Storm,
    /// The tape loop's one cycle as a line that dulls and frays with age, with the two
    /// read heads marked (Rust).
    Tape,
    /// Each oscillator as a firefly on a ring at its phase, with an arrow from the
    /// centre as long as the order parameter r (Huddle).
    Circle,
    /// The buffer as a strip of slices with the playhead, the recent shards lit on it
    /// and in a row beneath, coloured by what happened to each (Shard).
    Strip,
    /// Each recent drop as rings spreading on dark water, placed by pan and pitch and
    /// fading as they grow (Drip).
    Ripples,
    /// Each partial as a glowing column on the harmonic row, as tall as its level and
    /// blurred as wide as its band (Haze).
    Fog,
    /// The partials as dots on a spiral, one turn an octave, sized by their level
    /// (Spiral).
    Nautilus,
    /// A vectorscope: the newest note's last cycle as an L/R figure that opens into a
    /// circle, closes into a line and flips (Helix).
    Lissajous,
    /// One period of the output drawn round a circle, so the bloom harmonic H shows as
    /// H petals, glowing as the feedback opens (Bloom).
    Petals,
    /// A clock of the twelve pitch classes with each held note pulled off its
    /// equal-tempered mark by its retune (four times over, so cents show) (Just).
    Tuner,
    /// Each caller as an insect placed by its pan, ringed by its call as it swells
    /// (Cicada).
    Callers,
}

#[derive(Clone, Copy, Debug)]
pub struct Skin {
    pub fill: Fill,
    pub border: Color32,
    pub title: Color32,
    pub label: Color32,
    pub value: Color32,
    /// The knob arcs and highlights.
    pub accent: Color32,
    pub knob: KnobStyle,
    pub ornaments: &'static [Ornament],
    pub live: Option<Live>,
}

/// The shared look (Sine, and anything shown without an engine).
pub const DEFAULT: Skin = Skin {
    fill: Fill::Solid(theme::CARD),
    border: theme::CARD_BORDER,
    title: theme::TEXT,
    label: theme::MUTED,
    value: theme::DIM,
    accent: theme::VIOLET,
    knob: KnobStyle { cap: Cap::Round, body: theme::KNOB_BODY, rim: theme::KNOB_RIM, pointer: theme::TEXT, track: theme::TRACK, caps: &[], arc_from_cap: false },
    ornaments: &[],
    live: None,
};

/// Analog: a 70s monosynth. Black panel, a white legend line, skirted knobs, orange.
const ANALOG: Skin = Skin {
    fill: Fill::Gradient(rgb(0x1e1e20), rgb(0x111112)),
    border: rgb(0x3a3a3d),
    title: rgb(0xf2f2f2),
    label: rgb(0xdcdcdc),
    value: rgb(0x8a8a8a),
    accent: rgb(0xff8a2a),
    knob: KnobStyle { cap: Cap::Skirted, body: rgb(0x141414), rim: rgb(0x2f2f31), pointer: rgb(0xf2f2f2), track: rgb(0x2a2a2c), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Stripe { color: rgb(0xe8e8e8), y: 27.0, h: 1.5 }, Ornament::Screws],
    live: None,
};

/// Opal: 80s digital FM. Warm charcoal membrane, flat caps, thin coloured stripes and a
/// green, display-like value.
const OPAL: Skin = Skin {
    fill: Fill::Gradient(rgb(0x2c2823), rgb(0x1f1c19)),
    border: rgb(0x433d35),
    title: rgb(0xece5d6),
    label: rgb(0xcfc7b6),
    value: rgb(0x6fd99a),
    accent: rgb(0x5fd3a5),
    knob: KnobStyle { cap: Cap::Flat, body: rgb(0x3b362f), rim: rgb(0x4d463d), pointer: rgb(0xece5d6), track: rgb(0x3a352e), caps: &[], arc_from_cap: false },
    ornaments: &[
        Ornament::Stripe { color: rgb(0x9a3344), y: 27.0, h: 2.0 },
        Ornament::Stripe { color: rgb(0x2f8f86), y: 30.0, h: 2.0 },
        Ornament::Stripe { color: rgb(0xb79a3c), y: 33.0, h: 2.0 },
    ],
    live: None,
};

/// Squelch: a small silver bassline box. A light brushed panel, dark legends, small
/// black knobs, red.
const SQUELCH: Skin = Skin {
    fill: Fill::Gradient(rgb(0xcfd2d7), rgb(0xa8acb3)),
    border: rgb(0x8a8e95),
    title: rgb(0x1e1f22),
    label: rgb(0x26272b),
    value: rgb(0x4a4c52),
    accent: rgb(0xd8342c),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0x161616), rim: rgb(0x2c2c2e), pointer: rgb(0xf0f0f0), track: rgb(0x8d9198), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grain(rgb(0xbfc3c9)), Ornament::Screws],
    live: None,
};

const DB_BROWN: Color32 = rgb(0x7a4a26);
const DB_WHITE: Color32 = rgb(0xece4d2);
const DB_BLACK: Color32 = rgb(0x1a1a1a);
const DB_GREY: Color32 = rgb(0x3a3430);

/// Drawbar: a tonewheel organ. Wood cheeks, a cream line, and caps coloured like
/// drawbars by footage (brown subharmonics, white octaves, black the rest).
const DRAWBAR: Skin = Skin {
    fill: Fill::Gradient(rgb(0x2a1d14), rgb(0x18110b)),
    border: rgb(0x4a3424),
    title: rgb(0xf0e4c8),
    label: rgb(0xe6d8ba),
    value: rgb(0xa8967a),
    accent: rgb(0xf0b04a),
    knob: KnobStyle {
        cap: Cap::Round,
        body: DB_GREY,
        rim: rgb(0x4a3e34),
        pointer: rgb(0xf0e4c8),
        track: rgb(0x3a2a1e),
        caps: &[DB_BROWN, DB_BROWN, DB_WHITE, DB_WHITE, DB_BLACK, DB_WHITE, DB_BLACK, DB_BLACK, DB_WHITE],
        arc_from_cap: false,
    },
    ornaments: &[Ornament::WoodCheeks, Ornament::Stripe { color: rgb(0xe8dcc0), y: 27.0, h: 1.5 }],
    live: None,
};

/// Tine: a 70s electric piano. Black tolex, a brushed aluminium strip, red.
const TINE: Skin = Skin {
    fill: Fill::Gradient(rgb(0x171717), rgb(0x0e0e0e)),
    border: rgb(0x343434),
    title: rgb(0xeeeeee),
    label: rgb(0xd2d2d2),
    value: rgb(0x8c8c8c),
    accent: rgb(0xe0393e),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0x121212), rim: rgb(0x3a3a3a), pointer: rgb(0xeeeeee), track: rgb(0x2c2c2c), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Tolex, Ornament::Stripe { color: rgb(0xb4b8be), y: -10.0, h: 5.0 }],
    live: None,
};

/// Strand: a plucked string. Spruce, cream chicken-heads, a rosette.
const STRAND: Skin = Skin {
    fill: Fill::Gradient(rgb(0xdcbb84), rgb(0xb98f50)),
    border: rgb(0x8a6636),
    title: rgb(0x2a1c0b),
    label: rgb(0x34240f),
    value: rgb(0x5a4222),
    accent: rgb(0x7a3410),
    knob: KnobStyle { cap: Cap::Chicken, body: rgb(0xf1e6cc), rim: rgb(0x6e4e26), pointer: rgb(0x2a1c0b), track: rgb(0xa47c45), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grain(rgb(0xc9a368)), Ornament::SoundHole(rgb(0x3a2410))],
    live: None,
};

const KIT_RED: Color32 = rgb(0xd93a2b);
const KIT_ORANGE: Color32 = rgb(0xf08a24);
const KIT_YELLOW: Color32 = rgb(0xf2cf3a);
const KIT_CREAM: Color32 = rgb(0xece3cc);

/// Kit: an analog drum machine. Dark grey, caps in warm rows (red, orange, yellow,
/// cream) along the knobs.
const KIT: Skin = Skin {
    fill: Fill::Gradient(rgb(0x2b2b2d), rgb(0x1d1d1f)),
    border: rgb(0x46464a),
    title: rgb(0xf0f0f0),
    label: rgb(0xe2e2e2),
    value: rgb(0x9c9c9c),
    accent: rgb(0xf08a24),
    knob: KnobStyle {
        cap: Cap::Round,
        body: rgb(0x202022),
        rim: rgb(0x3c3c40),
        pointer: rgb(0x111111),
        track: rgb(0x3a3a3e),
        caps: &[
            KIT_RED, KIT_RED, KIT_RED, KIT_RED, KIT_ORANGE, KIT_ORANGE, KIT_ORANGE, KIT_ORANGE,
            KIT_YELLOW, KIT_YELLOW, KIT_YELLOW, KIT_YELLOW, KIT_CREAM, KIT_CREAM, KIT_CREAM, KIT_CREAM,
        ],
        arc_from_cap: true,
    },
    ornaments: &[Ornament::Screws],
    live: None,
};

/// A spectrum, one hue per knob.
const RAINBOW: [Color32; 16] = [
    rgb(0xff5a5a), rgb(0xff8a3d), rgb(0xffb83d), rgb(0xffe14d), rgb(0xc8f04d), rgb(0x7ee66a), rgb(0x4de0a0), rgb(0x45d8d8),
    rgb(0x4dbaf0), rgb(0x5a96ff), rgb(0x7a7aff), rgb(0x9a6aff), rgb(0xbe5ff0), rgb(0xe05ad8), rgb(0xff5aaa), rgb(0xff6a80),
];

/// Prism: black glass that splits light, a hue per knob.
const PRISM: Skin = Skin {
    fill: Fill::Gradient(rgb(0x0d0b16), rgb(0x06050b)),
    border: rgb(0x2c2742),
    title: rgb(0xeee9ff),
    label: rgb(0xcfc8ef),
    value: rgb(0x8d86b0),
    accent: rgb(0xc9b8ff),
    knob: KnobStyle { cap: Cap::Ring, body: rgb(0x14111f), rim: rgb(0x2a2540), pointer: rgb(0xeee9ff), track: rgb(0x221e33), caps: &RAINBOW, arc_from_cap: true },
    ornaments: &[Ornament::Rainbow],
    live: Some(Live::Bars),
};

/// Glyph: a phosphor pixel screen.
const GLYPH: Skin = Skin {
    fill: Fill::Solid(rgb(0x081008)),
    border: rgb(0x1d3a1d),
    title: rgb(0xb6f5b6),
    label: rgb(0x9be89b),
    value: rgb(0x5aa85a),
    accent: rgb(0x6dff6d),
    knob: KnobStyle { cap: Cap::Pixel, body: rgb(0x0f230f), rim: rgb(0x245024), pointer: rgb(0xb6f5b6), track: rgb(0x173317), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grid(rgb(0x0f220f)), Ornament::Scanlines],
    live: Some(Live::Pixels),
};

/// Chorale: velvet at dusk, soft caps.
const CHORALE: Skin = Skin {
    fill: Fill::Gradient(rgb(0x2c1033), rgb(0x120817)),
    border: rgb(0x4a2552),
    title: rgb(0xfde8f6),
    label: rgb(0xf0d6ea),
    value: rgb(0xb48cab),
    accent: rgb(0xff8fc8),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0x3a1a42), rim: rgb(0x5c3064), pointer: rgb(0xffe6f4), track: rgb(0x3a1d40), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Stars],
    live: Some(Live::Formants),
};

/// Hollow: an object on a dark plinth; the live backdrop tints with its material.
const HOLLOW: Skin = Skin {
    fill: Fill::Gradient(rgb(0x17150f), rgb(0x0c0b09)),
    border: rgb(0x3a352b),
    title: rgb(0xf2ecdf),
    label: rgb(0xe6dfd1),
    value: rgb(0x9c9486),
    accent: rgb(0xdcc79a),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0x26221c), rim: rgb(0x3e382e), pointer: rgb(0xf2ecdf), track: rgb(0x2e2a22), caps: &[], arc_from_cap: false },
    ornaments: &[],
    live: Some(Live::Modes),
};

/// Swarm: a twilight sky, a flock against it.
const SWARM: Skin = Skin {
    fill: Fill::Gradient(rgb(0x2c2452), rgb(0x0d0c18)),
    border: rgb(0x433a6e),
    title: rgb(0xf1eeff),
    label: rgb(0xe4e0ff),
    value: rgb(0x9b95c2),
    accent: rgb(0xffc36b),
    knob: KnobStyle { cap: Cap::Ring, body: rgb(0x1f1a3a), rim: rgb(0x3d3566), pointer: rgb(0xfff1d6), track: rgb(0x2c2650), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Stars],
    live: Some(Live::Birds),
};

/// Orbit: deep space, a glowing trajectory.
const ORBIT: Skin = Skin {
    fill: Fill::Gradient(rgb(0x080616), rgb(0x020208)),
    border: rgb(0x22264a),
    title: rgb(0xe6edff),
    label: rgb(0xc9d6ff),
    value: rgb(0x7f8ab0),
    accent: rgb(0x6ad8ff),
    knob: KnobStyle { cap: Cap::Ring, body: rgb(0x0e1024), rim: rgb(0x23284d), pointer: rgb(0xe6edff), track: rgb(0x1a1d38), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Stars],
    live: Some(Live::Trail),
};

/// The skin of an engine's card. Exhaustive: a new engine doesn't build without one.
const VV_IVORY: Color32 = rgb(0xeee4cc);
const VV_AMBER: Color32 = rgb(0xe89a3a);
const VV_BROWN: Color32 = rgb(0x7a4428);
const VV_SILVER: Color32 = rgb(0x8e9196);
const VV_DARK: Color32 = rgb(0x2a2626);

/// Velvet: a 70s string machine. A black brushed panel over walnut cheeks, a silver
/// legend strip, and flat rocker-like caps tinted per register (ivory violin, amber
/// viola, brown cello; silver for the rest).
const VELVET: Skin = Skin {
    fill: Fill::Gradient(rgb(0x1f1b1b), rgb(0x121010)),
    border: rgb(0x3e3533),
    title: rgb(0xf3ead6),
    label: rgb(0xe2d8c2),
    value: rgb(0xa89c86),
    accent: VV_AMBER,
    knob: KnobStyle {
        cap: Cap::Flat,
        body: VV_DARK,
        rim: rgb(0x4a4240),
        pointer: rgb(0x151212),
        track: rgb(0x34302e),
        caps: &[VV_IVORY, VV_AMBER, VV_BROWN, VV_SILVER, VV_SILVER, VV_SILVER, VV_SILVER, VV_SILVER, VV_SILVER, VV_AMBER],
        arc_from_cap: false,
    },
    ornaments: &[Ornament::WoodCheeks, Ornament::Grain(rgb(0x262121)), Ornament::Stripe { color: rgb(0xb8bcc2), y: 27.0, h: 2.0 }],
    live: None,
};

/// Scan: an 80s wavetable synth. A deep blue panel, a pale blue membrane strip with a
/// red line, flat grey caps, and a bright cyan display colour for the values.
const SCAN: Skin = Skin {
    fill: Fill::Gradient(rgb(0x16233a), rgb(0x0d1626)),
    border: rgb(0x2d4466),
    title: rgb(0xe8eef8),
    label: rgb(0xcfdaea),
    value: rgb(0x5fe0f0),
    accent: rgb(0x48c8e8),
    knob: KnobStyle { cap: Cap::Flat, body: rgb(0x9aa3ae), rim: rgb(0x5a6573), pointer: rgb(0x121820), track: rgb(0x26364f), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Stripe { color: rgb(0x9fb8d8), y: 25.5, h: 2.5 }, Ornament::Stripe { color: rgb(0xd8423a), y: 29.0, h: 1.2 }, Ornament::Scanlines],
    live: None,
};

/// Kink: a mid-80s home digital synth. A dark gunmetal panel ruled with a faint
/// membrane grid, one long coral line, pale grey flat caps and a pale blue display.
const KINK: Skin = Skin {
    fill: Fill::Gradient(rgb(0x2a2c30), rgb(0x1c1d20)),
    border: rgb(0x45484e),
    title: rgb(0xeceef2),
    label: rgb(0xd6d9de),
    value: rgb(0x9fd2ff),
    accent: rgb(0xf06a4a),
    knob: KnobStyle { cap: Cap::Flat, body: rgb(0xb9bcc2), rim: rgb(0x60646b), pointer: rgb(0x1a1b1e), track: rgb(0x3a3d43), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grid(rgb(0x2f3236)), Ornament::Stripe { color: rgb(0xf06a4a), y: 27.0, h: 1.5 }],
    live: None,
};

/// Compass: a late-80s vector synth. A black panel between wooden cheeks, a thin gold
/// line, dark knobs, and the four corner knobs capped in their own colours (North, East,
/// South, West), as a player would mark the points of the blend.
const COMPASS: Skin = Skin {
    fill: Fill::Gradient(rgb(0x1a1918), rgb(0x0f0e0e)),
    border: rgb(0x3e3a34),
    title: rgb(0xf1ebe0),
    label: rgb(0xddd6c8),
    value: rgb(0xe8c470),
    accent: rgb(0xd9a441),
    knob: KnobStyle {
        cap: Cap::Skirted,
        body: rgb(0x2b2a29),
        rim: rgb(0x55514b),
        pointer: rgb(0xf1ebe0),
        track: rgb(0x34312d),
        caps: &[rgb(0x6fa8dc), rgb(0xe0a050), rgb(0x7cbf7a), rgb(0xd47a8a)],
        arc_from_cap: false,
    },
    ornaments: &[Ornament::WoodCheeks, Ornament::Screws, Ornament::Stripe { color: rgb(0xd9a441), y: 27.0, h: 1.2 }],
    live: None,
};

/// Hammer: a concert grand. Black lacquer, ivory legends, the gold of the iron frame
/// on the values and arcs, and a thin line of red felt under the title.
const HAMMER: Skin = Skin {
    fill: Fill::Gradient(rgb(0x1b1b1d), rgb(0x0a0a0b)),
    border: rgb(0x3a3428),
    title: rgb(0xf4eedf),
    label: rgb(0xe4dcc8),
    value: rgb(0xdcbc6a),
    accent: rgb(0xc9a24a),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0x202022), rim: rgb(0x6e5c38), pointer: rgb(0xf4eedf), track: rgb(0x2e2b26), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Stripe { color: rgb(0x9a2228), y: 27.0, h: 2.0 }],
    live: None,
};

const SNAP_RED: Color32 = rgb(0xb8322a);
const SNAP_AMBER: Color32 = rgb(0xe0a23a);
const SNAP_BLACK: Color32 = rgb(0x1a1716);

/// Snap: a 70s clavinet. Black tolex in walnut cheeks, an aluminium rail, square caps
/// with the two switch rows (Pickup, Tone) in red and amber like rocker tabs.
const SNAP: Skin = Skin {
    fill: Fill::Gradient(rgb(0x1e1b19), rgb(0x121010)),
    border: rgb(0x4a3a2a),
    title: rgb(0xf2ece0),
    label: rgb(0xe6dccb),
    value: rgb(0xb9ad98),
    accent: SNAP_AMBER,
    knob: KnobStyle {
        cap: Cap::Flat,
        body: rgb(0x1a1716),
        rim: rgb(0x8e8a84),
        pointer: rgb(0xf2ece0),
        track: rgb(0x34302c),
        caps: &[SNAP_RED, SNAP_AMBER, SNAP_BLACK, SNAP_BLACK, SNAP_BLACK, SNAP_BLACK, SNAP_BLACK, SNAP_BLACK, SNAP_BLACK, SNAP_BLACK],
        arc_from_cap: false,
    },
    ornaments: &[Ornament::Tolex, Ornament::WoodCheeks, Ornament::Stripe { color: rgb(0xaeb2b6), y: -8.0, h: 3.0 }],
    live: None,
};

/// Quill: a French harpsichord. A painted lid in deep green with gold leaf bands, bone
/// and ebony caps like the natural and sharp keys.
const QUILL: Skin = Skin {
    fill: Fill::Gradient(rgb(0x24402f), rgb(0x16291d)),
    border: rgb(0xb8953c),
    title: rgb(0xf3e7c4),
    label: rgb(0xeee2bf),
    value: rgb(0xd8bd72),
    accent: rgb(0xd4ac4a),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0xece2c8), rim: rgb(0x9c7c32), pointer: rgb(0x1a1410), track: rgb(0x31503c), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Stripe { color: rgb(0xc9a24a), y: 27.0, h: 2.0 }, Ornament::Stripe { color: rgb(0xc9a24a), y: -8.0, h: 2.0 }, Ornament::Screws],
    live: None,
};

/// Vibe: a concert vibraphone. A dark frame, brushed-aluminium grain, champagne-gold
/// caps like the anodised bars, and a row of round tube ends along the bottom.
const VIBE: Skin = Skin {
    fill: Fill::Gradient(rgb(0x23262b), rgb(0x16181c)),
    border: rgb(0x5b5e64),
    title: rgb(0xf1ece1),
    label: rgb(0xe3ddd0),
    value: rgb(0xd6bf8a),
    accent: rgb(0xd9b878),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0xc9ab6a), rim: rgb(0x8d8f94), pointer: rgb(0x1c1c1e), track: rgb(0x34373d), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grain(rgb(0x2c3036)), Ornament::Stripe { color: rgb(0x8d8f94), y: -10.0, h: 4.0 }],
    live: None,
};

/// Breath: a wooden wind instrument. Dark grenadilla grain, silver keywork caps with a
/// pale ring like the pads, and a silver band.
const BREATH: Skin = Skin {
    fill: Fill::Gradient(rgb(0x2a1d18), rgb(0x1a1210)),
    border: rgb(0x6a5a50),
    title: rgb(0xf2ebe4),
    label: rgb(0xe6ddd4),
    value: rgb(0xc8c4c0),
    accent: rgb(0xd8dde2),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0xc9cdd2), rim: rgb(0x7d736c), pointer: rgb(0x221816), track: rgb(0x3a2a24), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grain(rgb(0x33241e)), Ornament::Stripe { color: rgb(0xb9bec4), y: 27.0, h: 2.0 }],
    live: None,
};

/// A violin: amber varnish on flamed maple, a black purfling line, ebony pegs for knobs.
const BOW: Skin = Skin {
    fill: Fill::Gradient(rgb(0x7a3e16), rgb(0x3c1c0c)),
    border: rgb(0x1c100a),
    title: rgb(0xf6ead2),
    label: rgb(0xf2e2c4),
    value: rgb(0xead6b0),
    accent: rgb(0xf0c27a),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0x1c1512), rim: rgb(0x6a4a32), pointer: rgb(0xf2e2c4), track: rgb(0x4a2410), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grain(rgb(0x8a4c22)), Ornament::Stripe { color: rgb(0x120a06), y: 27.0, h: 2.0 }],
    live: None,
};

const FOLD_BLUE: Color32 = rgb(0x2f6fb0);
const FOLD_ORANGE: Color32 = rgb(0xe0782a);
const FOLD_RED: Color32 = rgb(0xc8322e);

/// Fold: a 70s west-coast modular. A warm off-white aluminium panel with thin printed
/// section bands, and round caps colour-coded by section: blue for the oscillators,
/// orange for the folder, red for the low-pass gate.
const FOLD: Skin = Skin {
    fill: Fill::Gradient(rgb(0xe9e4d6), rgb(0xcdc7b6)),
    border: rgb(0x8f8a7c),
    title: rgb(0x1d1c1a),
    label: rgb(0x22211e),
    value: rgb(0x4b4840),
    accent: rgb(0xc8322e),
    knob: KnobStyle {
        cap: Cap::Round,
        body: rgb(0x1a1a1a),
        rim: rgb(0x3a3936),
        pointer: rgb(0xf4f1e8),
        track: rgb(0xb3ad9c),
        caps: &[
            FOLD_BLUE, FOLD_BLUE, FOLD_BLUE, FOLD_BLUE, FOLD_BLUE, FOLD_BLUE, FOLD_ORANGE, FOLD_ORANGE,
            FOLD_ORANGE, FOLD_RED, FOLD_RED, FOLD_RED, FOLD_RED, FOLD_RED, FOLD_RED,
        ],
        arc_from_cap: true,
    },
    ornaments: &[Ornament::Grain(rgb(0xdcd6c6)), Ornament::Stripe { color: rgb(0x2f6fb0), y: 27.0, h: 2.0 }, Ornament::Stripe { color: rgb(0x1d1c1a), y: -6.0, h: 1.0 }, Ornament::Screws],
    live: None,
};

/// Rip: a late-70s polysynth. A black panel between walnut cheeks, a thin white
/// legend line, silver-faced knobs on black skirts and amber arcs.
const RIP: Skin = Skin {
    fill: Fill::Gradient(rgb(0x1e1e20), rgb(0x121214)),
    border: rgb(0x050505),
    title: rgb(0xf2efe6),
    label: rgb(0xe8e4d8),
    value: rgb(0xb8b3a6),
    accent: rgb(0xf0a030),
    knob: KnobStyle { cap: Cap::Skirted, body: rgb(0xb9b9bc), rim: rgb(0x1a1a1a), pointer: rgb(0x111111), track: rgb(0x34343a), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::WoodCheeks, Ornament::Stripe { color: rgb(0xe8e4d8), y: 27.0, h: 1.0 }],
    live: None,
};

/// Grain: a granular texture box. Slate blue fading to night, a scatter of tiny
/// specks like a grain cloud, soft dark caps and sand-coloured arcs.
const GRAIN: Skin = Skin {
    fill: Fill::Gradient(rgb(0x2a3744), rgb(0x131a21)),
    border: rgb(0x0b1015),
    title: rgb(0xeef1f3),
    label: rgb(0xdfe6ea),
    value: rgb(0xaab8c2),
    accent: rgb(0xe8c07a),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0x2f3d4a), rim: rgb(0x46576a), pointer: rgb(0xf3e6c8), track: rgb(0x26313c), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Stars, Ornament::Stripe { color: rgb(0xe8c07a), y: 27.0, h: 1.0 }],
    live: None,
};

/// Pixel: an 8-bit game console. Charcoal plastic with a red stripe over a black one
/// across the top, faint scanlines like a TV, square pixel caps and red arcs.
const PIXEL: Skin = Skin {
    fill: Fill::Gradient(rgb(0x2c2c30), rgb(0x1b1b1e)),
    border: rgb(0x0a0a0b),
    title: rgb(0xf1f1f1),
    label: rgb(0xdedede),
    value: rgb(0xa9a9ae),
    accent: rgb(0xe0262e),
    knob: KnobStyle { cap: Cap::Pixel, body: rgb(0x4a4a50), rim: rgb(0x111113), pointer: rgb(0xf4f4f4), track: rgb(0x38383d), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Scanlines, Ornament::Stripe { color: rgb(0xc8202a), y: 26.0, h: 2.0 }, Ornament::Stripe { color: rgb(0x0a0a0b), y: 28.0, h: 2.0 }],
    live: None,
};

/// Lexi: a late-1970s talking learning toy. Bright red moulded plastic with a yellow
/// strip across the top, a dark display-window band below it, flat square cream keys
/// for knobs and yellow arcs.
const LEXI: Skin = Skin {
    fill: Fill::Gradient(rgb(0x9c1d1a), rgb(0x6e1210)),
    border: rgb(0x3a0807),
    title: rgb(0xfff4dc),
    label: rgb(0xfff0d2),
    value: rgb(0xffd98a),
    accent: rgb(0xffc72c),
    knob: KnobStyle { cap: Cap::Flat, body: rgb(0xe9dcc0), rim: rgb(0x5a100e), pointer: rgb(0x3a0807), track: rgb(0x5e0f0d), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Stripe { color: rgb(0xffc72c), y: 26.0, h: 3.0 }, Ornament::Stripe { color: rgb(0x1a0d08), y: 29.0, h: 2.0 }, Ornament::Screws],
    live: None,
};

/// Ether: an early electronic cabinet. Polished mahogany, thin brass art-deco lines top
/// and bottom, ivory bakelite knobs and a warm valve-glow amber.
const ETHER: Skin = Skin {
    fill: Fill::Gradient(rgb(0x5c2a18), rgb(0x34160c)),
    border: rgb(0x1e0c06),
    title: rgb(0xf6e8c8),
    label: rgb(0xf3e4c4),
    value: rgb(0xe6be7a),
    accent: rgb(0xf2b45a),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0xe6d8bc), rim: rgb(0x8a6a3a), pointer: rgb(0x3a1a0c), track: rgb(0x2a1008), caps: &[], arc_from_cap: false },
    ornaments: &[
        Ornament::Grain(rgb(0x6e3420)),
        Ornament::Stripe { color: rgb(0xc9a050), y: 26.0, h: 1.0 },
        Ornament::Stripe { color: rgb(0xc9a050), y: 29.0, h: 1.0 },
        Ornament::Stripe { color: rgb(0xc9a050), y: -6.0, h: 1.0 },
    ],
    live: None,
};

/// Jawari: a sitar's neck. Dark, oiled tun wood with bone inlay lines and a thin brass
/// one, bone chicken-head knobs and a saffron accent.
const JAWARI: Skin = Skin {
    fill: Fill::Gradient(rgb(0x3e1a0e), rgb(0x1f0c06)),
    border: rgb(0x120603),
    title: rgb(0xf4e6cc),
    label: rgb(0xf0e2c6),
    value: rgb(0xf0b04a),
    accent: rgb(0xf0a030),
    knob: KnobStyle { cap: Cap::Chicken, body: rgb(0xeee0c4), rim: rgb(0x7a4a22), pointer: rgb(0x2a1206), track: rgb(0x1a0904), caps: &[], arc_from_cap: false },
    ornaments: &[
        Ornament::Grain(rgb(0x4a2214)),
        Ornament::Stripe { color: rgb(0xe8dcc2), y: 26.0, h: 2.0 },
        Ornament::Stripe { color: rgb(0xc89a48), y: 30.0, h: 1.0 },
        Ornament::Stripe { color: rgb(0xe8dcc2), y: -8.0, h: 2.0 },
    ],
    live: None,
};

/// Bellows: an accordion's red pearl celluloid with chrome grille bands, ivory caps like
/// its register tabs.
const BELLOWS: Skin = Skin {
    fill: Fill::Gradient(rgb(0x7a1018), rgb(0x3a060c)),
    border: rgb(0x1c0306),
    title: rgb(0xfbeee8),
    label: rgb(0xf8e8e0),
    value: rgb(0xf2d8a0),
    accent: rgb(0xe8e8ee),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0xf2ead8), rim: rgb(0xb8bcc4), pointer: rgb(0x5a0a10), track: rgb(0x2a0408), caps: &[], arc_from_cap: false },
    ornaments: &[
        Ornament::Grain(rgb(0x8a1c26)),
        Ornament::Stripe { color: rgb(0xd8dce4), y: 26.0, h: 2.0 },
        Ornament::Stripe { color: rgb(0x8a8e98), y: 29.0, h: 1.0 },
        Ornament::Stripe { color: rgb(0xd8dce4), y: -10.0, h: 2.0 },
        Ornament::Stripe { color: rgb(0x8a8e98), y: -7.0, h: 1.0 },
        Ornament::Screws,
    ],
    live: None,
};

/// Undertow: a night sea, deep teal fading to black, foam-white labels and a sea-glass
/// accent, ring caps like buoys; the wave itself rolls behind the knobs.
const UNDERTOW: Skin = Skin {
    fill: Fill::Gradient(rgb(0x0c3442), rgb(0x03101a)),
    border: rgb(0x0a2a36),
    title: rgb(0xeaf7f6),
    label: rgb(0xd8efee),
    value: rgb(0x8fd8cf),
    accent: rgb(0x7fe8d8),
    knob: KnobStyle { cap: Cap::Ring, body: rgb(0x082430), rim: rgb(0x1d5260), pointer: rgb(0xeaf7f6), track: rgb(0x0a2c38), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grain(rgb(0x0f3e4c))],
    live: Some(Live::Surf),
};

/// Fern: a fictional greenhouse panel, moss to forest green with a pale frond accent and
/// soft round caps; one cycle of the fractal waveform grows behind the knobs.
const FERN: Skin = Skin {
    fill: Fill::Gradient(rgb(0x1f3a22), rgb(0x0a1a0d)),
    border: rgb(0x0d2410),
    title: rgb(0xeef6e4),
    label: rgb(0xdcebd0),
    value: rgb(0xb6e08a),
    accent: rgb(0xa8e070),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0x2a4a2c), rim: rgb(0x4e7a44), pointer: rgb(0xeef6e4), track: rgb(0x14301a), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grain(rgb(0x24442a))],
    live: Some(Live::Cycle),
};

/// Ratchet: an invented clockwork plate, gunmetal with brass caps and screws.
const RATCHET: Skin = Skin {
    fill: Fill::Gradient(rgb(0x34322d), rgb(0x161512)),
    border: rgb(0x0e0d0b),
    title: rgb(0xf4ead2),
    label: rgb(0xe6dcc4),
    value: rgb(0xf0c45a),
    accent: rgb(0xe0aa3c),
    knob: KnobStyle { cap: Cap::Ring, body: rgb(0x4a4438), rim: rgb(0xb08a3a), pointer: rgb(0xf4ead2), track: rgb(0x221f1a), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grid(rgb(0x2a2824)), Ornament::Screws],
    live: Some(Live::Wheels),
};

/// Bounce: an invented games-table felt, a white centre line and an orange ball.
const BOUNCE: Skin = Skin {
    fill: Fill::Gradient(rgb(0x1f5a4c), rgb(0x0c2e26)),
    border: rgb(0x08201a),
    title: rgb(0xf2f7f4),
    label: rgb(0xe0eee8),
    value: rgb(0xffb46a),
    accent: rgb(0xff9a3c),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0x2c6a5a), rim: rgb(0xd8e8e2), pointer: rgb(0xffffff), track: rgb(0x123e33), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grain(rgb(0x235f50)), Ornament::Stripe { color: rgb(0xe8f0ec), y: 27.0, h: 1.5 }],
    live: Some(Live::Balls),
};

/// Life: an invented culture dish under a microscope, deep indigo with cyan cells.
const LIFE: Skin = Skin {
    fill: Fill::Gradient(rgb(0x181c40), rgb(0x090b1e)),
    border: rgb(0x05061a),
    title: rgb(0xe8f4ff),
    label: rgb(0xd4e4f4),
    value: rgb(0x7cf4dc),
    accent: rgb(0x5ef0d0),
    knob: KnobStyle { cap: Cap::Pixel, body: rgb(0x262c5a), rim: rgb(0x4a5a9a), pointer: rgb(0xe8f4ff), track: rgb(0x121634), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grid(rgb(0x1e2450))],
    live: Some(Live::Cells),
};

/// Mesh: an invented tension frame, blue-grey steel with copper tuning lugs and a taut
/// sheet; the sheet's surface ripples behind the knobs.
const MESH: Skin = Skin {
    fill: Fill::Gradient(rgb(0x2c3a46), rgb(0x111920)),
    border: rgb(0x0a1016),
    title: rgb(0xeef3f6),
    label: rgb(0xdbe4ea),
    value: rgb(0xf2b07a),
    accent: rgb(0xe8945a),
    knob: KnobStyle { cap: Cap::Skirted, body: rgb(0x3a4a58), rim: rgb(0xb8743e), pointer: rgb(0xeef3f6), track: rgb(0x1a242e), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Screws],
    live: Some(Live::Sheet),
};

/// Sympathy: an invented lacquered zither, deep burgundy with gold strings and rings.
const SYMPATHY: Skin = Skin {
    fill: Fill::Gradient(rgb(0x3e1624), rgb(0x1a0910)),
    border: rgb(0x12060b),
    title: rgb(0xfaeede),
    label: rgb(0xf0dcc8),
    value: rgb(0xf0cc78),
    accent: rgb(0xe8c26a),
    knob: KnobStyle { cap: Cap::Ring, body: rgb(0x4e2030), rim: rgb(0xc89a48), pointer: rgb(0xfaeede), track: rgb(0x2a0e18), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grain(rgb(0x461a2a))],
    live: Some(Live::Links),
};

/// Squall: an invented storm-warning panel, slate cloud greys with an electric yellow.
const SQUALL: Skin = Skin {
    fill: Fill::Gradient(rgb(0x2e3844), rgb(0x10151c)),
    border: rgb(0x0a0e13),
    title: rgb(0xeef2f6),
    label: rgb(0xd8e0e8),
    value: rgb(0xf6e06a),
    accent: rgb(0xf2d84a),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0x3c4856), rim: rgb(0x8a9aac), pointer: rgb(0xeef2f6), track: rgb(0x1a222c), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grain(rgb(0x34404c))],
    live: Some(Live::Storm),
};

/// Rust: an invented loop deck, oxide brown with a cream label strip and amber VU light.
const RUST: Skin = Skin {
    fill: Fill::Gradient(rgb(0x3b2a22), rgb(0x18100c)),
    border: rgb(0x0e0806),
    title: rgb(0xf6ead8),
    label: rgb(0xecdcc4),
    value: rgb(0xf2b46a),
    accent: rgb(0xe08a4a),
    knob: KnobStyle { cap: Cap::Skirted, body: rgb(0x2a1d17), rim: rgb(0x9a6a48), pointer: rgb(0xf6ead8), track: rgb(0x22160f), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Tolex, Ornament::Screws],
    live: Some(Live::Tape),
};

/// Huddle: an invented night meadow, deep green-black with firefly yellow-green glows.
const HUDDLE: Skin = Skin {
    fill: Fill::Gradient(rgb(0x16281f), rgb(0x070f0b)),
    border: rgb(0x040906),
    title: rgb(0xeef6e4),
    label: rgb(0xdcead0),
    value: rgb(0xd6f07a),
    accent: rgb(0xc8ec5a),
    knob: KnobStyle { cap: Cap::Ring, body: rgb(0x1e3428), rim: rgb(0x7a9a5a), pointer: rgb(0xeef6e4), track: rgb(0x0f1c15), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grain(rgb(0x1c3026))],
    live: Some(Live::Circle),
};

/// Shard: an invented broken screen, blue-black glass with cyan and magenta fringes.
const SHARD: Skin = Skin {
    fill: Fill::Gradient(rgb(0x141a26), rgb(0x06080e)),
    border: rgb(0x020306),
    title: rgb(0xeaf4fa),
    label: rgb(0xd6e2ec),
    value: rgb(0x7af0f6),
    accent: rgb(0x4ee0ec),
    knob: KnobStyle { cap: Cap::Flat, body: rgb(0x1e2634), rim: rgb(0xc85ad8), pointer: rgb(0xeaf4fa), track: rgb(0x0e1320), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Scanlines, Ornament::Stripe { color: rgb(0xc85ad8), y: 27.0, h: 1.2 }],
    live: Some(Live::Strip),
};

/// Drip: an invented grotto pool, deep teal-black water with pale aqua highlights.
const DRIP: Skin = Skin {
    fill: Fill::Gradient(rgb(0x0f2a30), rgb(0x04100f)),
    border: rgb(0x020807),
    title: rgb(0xe6f6f4),
    label: rgb(0xd2eae6),
    value: rgb(0x8ef0e0),
    accent: rgb(0x5ad8d0),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0x173a40), rim: rgb(0x6aa8a8), pointer: rgb(0xe6f6f4), track: rgb(0x0a1e22), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grain(rgb(0x14343a))],
    live: Some(Live::Ripples),
};

/// Haze: an invented misty dawn, soft grey-violet fading to pale, with a warm glow.
const HAZE: Skin = Skin {
    fill: Fill::Gradient(rgb(0x2c2a38), rgb(0x14131c)),
    border: rgb(0x0a090e),
    title: rgb(0xf2eef6),
    label: rgb(0xe2dcea),
    value: rgb(0xf6d8b0),
    accent: rgb(0xf0b890),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0x3a3648), rim: rgb(0x9a90b0), pointer: rgb(0xf2eef6), track: rgb(0x1c1a26), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grain(rgb(0x34303f))],
    live: Some(Live::Fog),
};

/// Spiral: an invented mathematician's slate, deep indigo with brass rules and figures.
const SPIRAL: Skin = Skin {
    fill: Fill::Gradient(rgb(0x1a1c34), rgb(0x0a0b18)),
    border: rgb(0x05060c),
    title: rgb(0xf0ead6),
    label: rgb(0xe2dcc6),
    value: rgb(0xe8c878),
    accent: rgb(0xd8b060),
    knob: KnobStyle { cap: Cap::Ring, body: rgb(0x262a4a), rim: rgb(0xb89858), pointer: rgb(0xf0ead6), track: rgb(0x10122a), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grid(rgb(0x20233e)), Ornament::Stripe { color: rgb(0xb89858), y: 27.0, h: 1.0 }],
    live: Some(Live::Nautilus),
};

/// Helix: an invented oscilloscope bench, phosphor green on deep blue-black glass.
const HELIX: Skin = Skin {
    fill: Fill::Gradient(rgb(0x0e1a22), rgb(0x050a0e)),
    border: rgb(0x020406),
    title: rgb(0xe8f6ee),
    label: rgb(0xd2e8dc),
    value: rgb(0x8cf0b4),
    accent: rgb(0x5ae894),
    knob: KnobStyle { cap: Cap::Skirted, body: rgb(0x1a2a32), rim: rgb(0x6a9a88), pointer: rgb(0xe8f6ee), track: rgb(0x0a1418), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Grid(rgb(0x14262a)), Ornament::Screws],
    live: Some(Live::Lissajous),
};

const BLOOM: Skin = Skin {
    fill: Fill::Gradient(rgb(0x2c1614), rgb(0x150a09)),
    border: rgb(0x080404),
    title: rgb(0xf6e8d0),
    label: rgb(0xecdcc2),
    value: rgb(0xffc47a),
    accent: rgb(0xff9a3c),
    knob: KnobStyle { cap: Cap::Chicken, body: rgb(0x1c1311), rim: rgb(0x8c6c52), pointer: rgb(0xf6e8d0), track: rgb(0x1c0f0d), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Tolex, Ornament::Screws],
    live: Some(Live::Petals),
};

const JUST: Skin = Skin {
    fill: Fill::Gradient(rgb(0x14232c), rgb(0x0a1218)),
    border: rgb(0x04080a),
    title: rgb(0xf2ead4),
    label: rgb(0xe2dac4),
    value: rgb(0xe8c878),
    accent: rgb(0xd8b45c),
    knob: KnobStyle { cap: Cap::Ring, body: rgb(0x16262e), rim: rgb(0x8a7a52), pointer: rgb(0xf2ead4), track: rgb(0x0c181e), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Screws],
    live: Some(Live::Tuner),
};

const CICADA: Skin = Skin {
    fill: Fill::Gradient(rgb(0x18220e), rgb(0x0a1006)),
    border: rgb(0x040602),
    title: rgb(0xeef4d8),
    label: rgb(0xdce6c4),
    value: rgb(0xc8ec6a),
    accent: rgb(0xb4e04c),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0x1e2a14), rim: rgb(0x6e8a44), pointer: rgb(0xeef4d8), track: rgb(0x0e1608), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Stars],
    live: Some(Live::Callers),
};

/// Corona: a drone machine's enamelled panel, maize yellow fading to cream, with small
/// black knobs, a dark rule under the title and a warm orange-red arc.
const CORONA: Skin = Skin {
    fill: Fill::Gradient(rgb(0xf0c94a), rgb(0xf3e2b0)),
    border: rgb(0xa8862a),
    title: rgb(0x221a08),
    label: rgb(0x2a210c),
    value: rgb(0x5a4614),
    accent: rgb(0xd2401e),
    knob: KnobStyle { cap: Cap::Round, body: rgb(0x1a1814), rim: rgb(0x3a352c), pointer: rgb(0xf6efd8), track: rgb(0xc8a84c), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::Stripe { color: rgb(0x2a210c), y: 27.0, h: 1.5 }, Ornament::Screws],
    live: None,
};

const IV_WHITE: Color32 = rgb(0xf2ead6);
const IV_BLACK: Color32 = rgb(0x141414);

/// Ivory: a concert grand's fallboard. Deep gloss lacquer, caps alternating ivory and
/// ebony like the keys, a thin gold line and the hammer felt's red on the arcs.
const IVORY: Skin = Skin {
    fill: Fill::Gradient(rgb(0x26262a), rgb(0x050506)),
    border: rgb(0x2e2e32),
    title: rgb(0xf6f0e2),
    label: rgb(0xe8e0cc),
    value: rgb(0xd8c48e),
    accent: rgb(0xc2303a),
    knob: KnobStyle {
        cap: Cap::Round,
        body: rgb(0x18181a),
        rim: rgb(0x58585e),
        pointer: rgb(0xc2303a),
        track: rgb(0x2a2a2e),
        caps: &[IV_WHITE, IV_BLACK, IV_WHITE, IV_BLACK, IV_WHITE, IV_WHITE, IV_BLACK, IV_WHITE, IV_BLACK, IV_WHITE, IV_BLACK, IV_WHITE, IV_WHITE, IV_BLACK, IV_WHITE, IV_BLACK],
        arc_from_cap: false,
    },
    ornaments: &[Ornament::Stripe { color: rgb(0xc9a24a), y: 27.0, h: 1.0 }],
    live: None,
};

/// Walnut: a 70s monosynth in its wooden case. Walnut cheeks and grain around a warm
/// black panel, a cream legend line, black skirted knobs with brushed-aluminium caps,
/// and an amber arc. (Analog is the plain black panel with orange.)
const WALNUT: Skin = Skin {
    fill: Fill::Gradient(rgb(0x221e1a), rgb(0x12100e)),
    border: rgb(0x5a4430),
    title: rgb(0xf3ead6),
    label: rgb(0xeee3c8),
    value: rgb(0xd9b46a),
    accent: rgb(0xe8a23a),
    knob: KnobStyle { cap: Cap::Skirted, body: rgb(0xb9bcc0), rim: rgb(0x141210), pointer: rgb(0xf3ead6), track: rgb(0x2c2722), caps: &[], arc_from_cap: false },
    ornaments: &[Ornament::WoodCheeks, Ornament::Grain(rgb(0x2a231d)), Ornament::Stripe { color: rgb(0xe8dcc0), y: 27.0, h: 1.2 }],
    live: None,
};

pub fn skin(kind: EngineKind) -> &'static Skin {
    match kind {
        EngineKind::Sine => &DEFAULT,
        EngineKind::Analog => &ANALOG,
        EngineKind::Fm => &OPAL,
        EngineKind::Pluck => &STRAND,
        EngineKind::Prism => &PRISM,
        EngineKind::Glyph => &GLYPH,
        EngineKind::Organ => &DRAWBAR,
        EngineKind::Acid => &SQUELCH,
        EngineKind::Chorale => &CHORALE,
        EngineKind::Epiano => &TINE,
        EngineKind::Drums => &KIT,
        EngineKind::Hollow => &HOLLOW,
        EngineKind::Swarm => &SWARM,
        EngineKind::Orbit => &ORBIT,
        EngineKind::Strings => &VELVET,
        EngineKind::Wavetable => &SCAN,
        EngineKind::Pd => &KINK,
        EngineKind::Vector => &COMPASS,
        EngineKind::Piano => &HAMMER,
        EngineKind::Clav => &SNAP,
        EngineKind::Harpsi => &QUILL,
        EngineKind::Vibes => &VIBE,
        EngineKind::Wind => &BREATH,
        EngineKind::Bowed => &BOW,
        EngineKind::West => &FOLD,
        EngineKind::Sync => &RIP,
        EngineKind::Granular => &GRAIN,
        EngineKind::Chip => &PIXEL,
        EngineKind::Speech => &LEXI,
        EngineKind::Theremin => &ETHER,
        EngineKind::Sitar => &JAWARI,
        EngineKind::Reed => &BELLOWS,
        EngineKind::Undertow => &UNDERTOW,
        EngineKind::Fern => &FERN,
        EngineKind::Ratchet => &RATCHET,
        EngineKind::Bounce => &BOUNCE,
        EngineKind::Life => &LIFE,
        EngineKind::Mesh => &MESH,
        EngineKind::Sympathy => &SYMPATHY,
        EngineKind::Squall => &SQUALL,
        EngineKind::Rust => &RUST,
        EngineKind::Huddle => &HUDDLE,
        EngineKind::Shard => &SHARD,
        EngineKind::Drip => &DRIP,
        EngineKind::Haze => &HAZE,
        EngineKind::Spiral => &SPIRAL,
        EngineKind::Helix => &HELIX,
        EngineKind::Bloom => &BLOOM,
        EngineKind::Just => &JUST,
        EngineKind::Cicada => &CICADA,
        EngineKind::Corona => &CORONA,
        // its own skin comes with its last milestone (D93)
        EngineKind::Ivory => &IVORY,
        EngineKind::Walnut => &WALNUT,
    }
}

/// WCAG relative luminance (0..1).
pub fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.039_28 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// WCAG contrast ratio between two colours (1..21).
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The engine's colour in lists such as the preset menu: its skin's accent, lightened
/// until it reads on the menu's dark background (contrast 4.5 or more).
pub fn list_colour(kind: EngineKind) -> Color32 {
    let mut c = skin(kind).accent;
    for _ in 0..12 {
        if contrast(c, theme::CARD) >= 4.5 {
            break;
        }
        let up = |v: u8| v + ((255 - v as u16) * 2 / 9) as u8;
        c = Color32::from_rgb(up(c.r()), up(c.g()), up(c.b()));
    }
    c
}

/// A pointer colour that shows on `cap`.
pub fn pointer_on(cap: Color32, pointer: Color32) -> Color32 {
    if contrast(cap, pointer) >= 3.0 { pointer } else if luminance(cap) > 0.3 { rgb(0x141414) } else { rgb(0xf2f2f2) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_engine_colour_reads_in_the_preset_menu() {
        for kind in EngineKind::ALL {
            let c = list_colour(kind);
            assert!(contrast(c, theme::CARD) >= 4.5, "{}: {:.2}", kind.info().name, contrast(c, theme::CARD));
        }
    }

    #[test]
    fn every_skin_keeps_its_text_readable_on_its_card() {
        for kind in EngineKind::ALL {
            let s = skin(kind);
            for bg in s.fill.stops() {
                let name = kind.info().name;
                assert!(contrast(s.title, bg) >= 4.5, "{name}: title contrast {:.2}", contrast(s.title, bg));
                assert!(contrast(s.label, bg) >= 4.5, "{name}: label contrast {:.2}", contrast(s.label, bg));
                // values are dim until hovered, as in the shared look
                assert!(contrast(s.value, bg) >= 2.4, "{name}: value contrast {:.2}", contrast(s.value, bg));
            }
        }
    }

    #[test]
    fn the_shared_look_is_the_default_skin() {
        assert_eq!(skin(EngineKind::Sine).accent, theme::VIOLET);
    }

    #[test]
    fn classic_designs_have_no_live_backdrop_and_new_ideas_do() {
        for kind in [EngineKind::Analog, EngineKind::Fm, EngineKind::Pluck, EngineKind::Organ, EngineKind::Acid, EngineKind::Epiano, EngineKind::Drums] {
            assert!(skin(kind).live.is_none(), "{}", kind.info().name);
        }
        for kind in [EngineKind::Prism, EngineKind::Glyph, EngineKind::Chorale, EngineKind::Hollow, EngineKind::Swarm, EngineKind::Orbit] {
            assert!(skin(kind).live.is_some(), "{}", kind.info().name);
        }
    }
}
