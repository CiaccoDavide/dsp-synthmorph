//! The voice allocator every part shares, whatever its engine: which slot plays a
//! new note, which note is stolen at the polyphony limit, and the sustain pedal.
//!
//! There are [`SLOTS`] physical slots for at most [`MAX_VOICES`] live notes. The
//! spare slots let a stolen voice fade out (the envelope's kill fade) while the new
//! note starts in another slot, so stealing never clicks.

/// Most notes a part plays at once.
pub const MAX_VOICES: usize = 32;
/// Spare slots for stolen voices to fade out in.
pub const STEAL_RESERVE: usize = 8;
/// Physical voice slots per part. Engines size their per-voice state with this.
pub const SLOTS: usize = MAX_VOICES + STEAL_RESERVE;

#[derive(Clone, Copy, Debug, Default)]
pub struct Slot {
    pub note: u8,
    pub channel: u8,
    /// When the note started (larger = newer).
    pub age: u64,
    /// The key is down.
    pub held: bool,
    /// The key is up but the sustain pedal holds the note.
    pub sustained: bool,
    /// Counts toward polyphony: playing, not stolen and not finished.
    pub live: bool,
    /// Making sound (live, releasing or fading out after a steal).
    pub busy: bool,
}

/// What a note-on got: the slot to play in, and a voice to fade out to make room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Alloc {
    pub slot: usize,
    pub steal: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Allocator {
    slots: [Slot; SLOTS],
    clock: u64,
}

impl Default for Allocator {
    fn default() -> Self {
        Self { slots: [Slot::default(); SLOTS], clock: 0 }
    }
}

impl Allocator {
    pub fn slot(&self, v: usize) -> &Slot {
        &self.slots[v]
    }

    pub fn live_count(&self) -> usize {
        self.slots.iter().filter(|s| s.live).count()
    }

    pub fn busy(&self, v: usize) -> bool {
        self.slots[v].busy
    }

    /// Start `note` with at most `limit` live notes. A note already sounding on the same
    /// key is stolen first (a clean retrigger); then, at the limit, the oldest released
    /// note, then the oldest held one.
    pub fn note_on(&mut self, channel: u8, note: u8, limit: usize) -> Alloc {
        let limit = limit.clamp(1, MAX_VOICES);
        self.clock += 1;
        let same = (0..SLOTS).find(|&v| {
            let s = &self.slots[v];
            s.live && s.channel == channel && s.note == note
        });
        let steal = same.or_else(|| {
            if self.live_count() < limit {
                return None;
            }
            let oldest = |released_only: bool| {
                (0..SLOTS)
                    .filter(|&v| {
                        let s = &self.slots[v];
                        s.live && (!released_only || (!s.held && !s.sustained))
                    })
                    .min_by_key(|&v| self.slots[v].age)
            };
            oldest(true).or_else(|| oldest(false))
        });
        if let Some(v) = steal {
            self.slots[v].live = false;
        }
        // a free slot; if all are busy, reuse the oldest one that is only fading out
        let slot = (0..SLOTS)
            .find(|&v| !self.slots[v].busy)
            .or_else(|| (0..SLOTS).filter(|&v| !self.slots[v].live).min_by_key(|&v| self.slots[v].age))
            .unwrap_or(0);
        self.slots[slot] = Slot { note, channel, age: self.clock, held: true, sustained: false, live: true, busy: true };
        Alloc { slot, steal }
    }

    /// Key up on slot `v` if it plays `note` on `channel`. Returns true when the voice
    /// should start its release (false when the pedal holds it, or it doesn't match).
    pub fn note_off(&mut self, v: usize, channel: u8, note: u8, pedal: bool) -> bool {
        let s = &mut self.slots[v];
        if !(s.live && s.held && s.channel == channel && s.note == note) {
            return false;
        }
        s.held = false;
        s.sustained = pedal;
        !pedal
    }

    /// Pedal up: true when slot `v` was only held by the pedal and should release now.
    pub fn pedal_up(&mut self, v: usize, channel: u8) -> bool {
        let s = &mut self.slots[v];
        if s.live && s.sustained && s.channel == channel {
            s.sustained = false;
            return true;
        }
        false
    }

    /// The voice holding `note` on `channel` with its key down, if any (released and
    /// pedal-held notes are skipped): where a per-note expression goes.
    pub fn find(&self, channel: u8, note: u8) -> Option<usize> {
        (0..SLOTS).find(|&v| {
            let s = &self.slots[v];
            s.live && s.held && s.channel == channel && s.note == note
        })
    }

    /// Slot `v` now plays `note` on `channel` with its key down (a legato move: the voice
    /// keeps sounding, only its note changes).
    pub fn retarget(&mut self, v: usize, channel: u8, note: u8) {
        self.clock += 1;
        let s = &mut self.slots[v];
        s.note = note;
        s.channel = channel;
        s.age = self.clock;
        s.held = true;
        s.sustained = false;
    }

    /// The voice stopped counting toward polyphony (stolen or panicked) but may still fade.
    pub fn retire(&mut self, v: usize) {
        self.slots[v].live = false;
        self.slots[v].held = false;
        self.slots[v].sustained = false;
    }

    /// The voice is silent: its slot is free again.
    pub fn finished(&mut self, v: usize) {
        self.slots[v] = Slot { age: self.slots[v].age, ..Slot::default() };
    }
}

/// Most keys a part remembers as held (for mono's last-note priority).
pub const KEY_STACK: usize = 128;

/// A key that is down, as it was played.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Key {
    pub channel: u8,
    pub note: u8,
    pub velocity: f32,
    pub id: Option<i32>,
}

/// The keys held down on a part, oldest first: mono and legato play the newest and fall
/// back to the next one when it is released. Fixed size, so it never allocates.
#[derive(Clone, Debug)]
pub struct KeyStack {
    keys: [Key; KEY_STACK],
    len: usize,
}

impl Default for KeyStack {
    fn default() -> Self {
        Self { keys: [Key::default(); KEY_STACK], len: 0 }
    }
}

impl KeyStack {
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The key went down (a key already down moves to the top). When full, the oldest is forgotten.
    pub fn push(&mut self, key: Key) {
        self.remove(key.channel, key.note);
        if self.len == KEY_STACK {
            self.keys.copy_within(1.., 0);
            self.len -= 1;
        }
        self.keys[self.len] = key;
        self.len += 1;
    }

    /// The keys down, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = &Key> {
        self.keys[..self.len].iter()
    }

    /// The key went up. Returns true when it was down.
    pub fn remove(&mut self, channel: u8, note: u8) -> bool {
        match self.keys[..self.len].iter().position(|k| k.channel == channel && k.note == note) {
            Some(i) => {
                self.keys.copy_within(i + 1..self.len, i);
                self.len -= 1;
                true
            }
            None => false,
        }
    }

    pub fn contains(&self, channel: u8, note: u8) -> bool {
        self.keys[..self.len].iter().any(|k| k.channel == channel && k.note == note)
    }

    /// The newest key still down.
    pub fn last(&self) -> Option<Key> {
        self.len.checked_sub(1).map(|i| self.keys[i])
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }
}
