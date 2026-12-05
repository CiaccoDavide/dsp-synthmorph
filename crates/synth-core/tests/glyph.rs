//! The Glyph engine, heard from outside: each row at its pitch, the picture read back
//! from the sound pixel for pixel, columns on time, no clicks at column edges, Spell
//! spelling a word (and starting again after every key is lifted), Normalise evening
//! out the columns, Loop repeating while held, and macros that stay finite.

mod common;
use common::*;
use synth_core::engines::glyph::INFO;
use synth_core::engines::glyph_data::{of_char, GLYPHS, GLYPH_NAMES, ROWS};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

/// Part 1 on Glyph with its defaults; a flat amp envelope with a long release.
fn glyph() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Glyph;
    p.macros = EngineKind::Glyph.default_macros();
    p.amp = Adsr { attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.05 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

fn index(name: &str) -> f32 {
    GLYPH_NAMES.iter().position(|&n| n == name).unwrap_or_else(|| panic!("no glyph {name}")) as f32
}

/// A fixed glyph, every lit pixel at the same level (no Normalise, no Tilt).
fn fixed(name: &str, speed: f32, step: f32) -> Settings {
    let mut s = glyph();
    set(&mut s, "glyph", index(name));
    set(&mut s, "speed", speed);
    set(&mut s, "rowstep", step);
    set(&mut s, "normalise", 0.0);
    set(&mut s, "tilt", 0.0);
    s
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, 1.0)], seconds)
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

/// Read a picture back from the sound: for each column, an FFT over the middle of
/// the column at each row's frequency; a pixel is lit when its row is within 10 dB of
/// the loudest pixel anywhere in the picture.
fn recover(out: &[f32], start: usize, cols: usize, note: f32, step: f32, speed: f32) -> Vec<[bool; ROWS]> {
    let col_len = SR / speed;
    let levels: Vec<[f32; ROWS]> = (0..cols)
        .map(|c| {
            let mid = start + ((c as f32 + 0.5) * col_len) as usize;
            let w = &out[mid - 4096..mid + 4096];
            std::array::from_fn(|r| partial(w, note_hz(note + r as f32 * step)))
        })
        .collect();
    let top = levels.iter().flatten().fold(0.0f32, |m, &v| m.max(v));
    levels.iter().map(|col| std::array::from_fn(|r| col[r] > top * 0.316)).collect()
}

/// The glyph's own pixels, column by column.
fn bitmap(g: usize, cols: usize) -> Vec<[bool; ROWS]> {
    (0..cols).map(|c| std::array::from_fn(|r| GLYPHS[g].lit(c, r))).collect()
}

#[test]
fn each_row_sounds_at_its_pitch() {
    // the slope lights one pixel per column: row 0 in column 0, row 4 in column 4
    let out = play(&fixed("Slope", 2.0, 1.0), 69, 2.5);
    let row0 = peak_hz(&out[secs(0.1)..secs(0.1) + 16_384]);
    let row4 = peak_hz(&out[secs(2.1)..secs(2.1) + 16_384]);
    assert!(cents(row0, 440.0).abs() < 1.0, "row 0 at {row0:.2} Hz");
    assert!(cents(row4, 440.0 * (4.0f32 / 12.0).exp2()).abs() < 1.0, "row 4 at {row4:.2} Hz");
}

#[test]
fn the_picture_can_be_read_back_from_the_sound() {
    for name in ["H", "Heart", "Smiley"] {
        let g = index(name) as usize;
        let cols = GLYPHS[g].width();
        let out = play(&fixed(name, 5.0, 2.0), 72, cols as f32 / 5.0 + 0.1);
        let got = recover(&out, 0, cols, 72.0, 2.0, 5.0);
        assert_eq!(got, bitmap(g, cols), "{name} reads back differently");
    }
}

#[test]
fn columns_arrive_on_time() {
    // H is 10 columns and a 2-column gap: at 20 columns a second the sound stops at 0.5 s
    let mut s = fixed("H", 20.0, 1.0);
    set(&mut s, "smear", 0.001);
    let out = play(&s, 60, 0.8);
    // columns 8 and 9 (0.4 to 0.5 s) light 14 rows: a steady level to fall from
    let held = rms(&out[secs(0.42)..secs(0.48)]);
    let t = (secs(0.43)..secs(0.7)).step_by(24).find(|&i| rms(&out[i..i + 240]) < 0.1 * held).unwrap();
    let t = (t + 120) as f32 / SR;
    assert!((t - 0.5).abs() < 0.006, "column 10 began at {t:.4} s");
}

#[test]
fn column_edges_do_not_click() {
    let mut s = fixed("Checker", 20.0, 1.0);
    set(&mut s, "smear", 0.001);
    let out = play(&s, 60, 0.9);
    let col = secs(0.05);
    let edges = (1..16).map(|c| max_step(&out[c * col - 48..c * col + 144])).fold(0.0, f32::max);
    let middles = (1..16).map(|c| max_step(&out[c * col + 600..c * col + 1800])).fold(0.0, f32::max);
    assert!(edges < 1.5 * middles, "max step {edges:.4} at the edges, {middles:.4} inside the columns");
}

#[test]
fn spell_mode_spells_hello_and_starts_again_after_a_lift() {
    let mut s = fixed("A", 5.0, 2.0);
    set(&mut s, "mode", 1.0);
    set(&mut s, "word", 3.0); // HELLO
    let letter = 12.0 / 5.0;
    let notes = [72u8, 74, 76, 77, 79];
    let mut events = Vec::new();
    for (k, &n) in notes.iter().enumerate() {
        // legato: each key is let go just after the next one comes down
        events.push((secs(k as f32 * letter), on(secs(k as f32 * letter) as u32, n, 1.0)));
        events.push((secs((k + 1) as f32 * letter + 0.05), off(secs((k + 1) as f32 * letter + 0.05) as u32, n)));
    }
    // every key up, then a new note: the word starts again
    let again = 5.0 * letter + 0.5;
    events.push((secs(again), on(secs(again) as u32, 72, 1.0)));
    events.sort_by_key(|e| e.0);
    let events: Vec<_> = events.into_iter().map(|e| e.1).collect();
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &events, again + letter);
    for (k, (&n, ch)) in notes.iter().zip(b"HELLO").enumerate() {
        let got = recover(&out, secs(k as f32 * letter), 10, n as f32, 2.0, 5.0);
        assert_eq!(got, bitmap(of_char(*ch).unwrap(), 10), "note {k} is not {}", *ch as char);
    }
    let got = recover(&out, secs(again), 10, 72.0, 2.0, 5.0);
    assert_eq!(got, bitmap(of_char(b'H').unwrap(), 10), "after the lift the word did not start again");
}

#[test]
fn normalise_evens_out_full_and_sparse_columns() {
    // the logo's 15th column is lit top to bottom; the slope lights one pixel a column
    let level = |name: &str, col: f32| {
        let mut s = fixed(name, 5.0, 1.0);
        set(&mut s, "normalise", 1.0);
        let out = play(&s, 48, (col + 1.0) / 5.0);
        let mid = secs((col + 0.5) / 5.0);
        db(rms(&out[mid - 4096..mid + 4096]))
    };
    let (full, single) = (level("Logo", 14.0), level("Slope", 5.0));
    assert!((full - single).abs() < 3.0, "a full column at {full:.1} dB, one pixel at {single:.1} dB");
}

#[test]
fn loop_repeats_while_held_and_finishes_its_pass_after_key_up() {
    let energy = |looping: bool| {
        let mut s = fixed("H", 20.0, 1.0);
        set(&mut s, "loop", if looping { 1.0 } else { 0.0 });
        s.parts[0].amp.release = 2.0;
        let mut synth = Synth::new(SR, BLOCK);
        let out = render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(0.95) as u32, 60)], 2.0);
        // a second pass starts at 0.6 s; after key-up (0.95 s) that pass ends at 1.1 s
        (rms(&out[secs(0.62)..secs(0.68)]), rms(&out[secs(1.0)..secs(1.05)]), rms(&out[secs(1.25)..secs(1.9)]))
    };
    let (second, finishing, after) = energy(true);
    assert!(second > 0.01 && finishing > 0.01, "Loop: the second pass is silent ({second:.4}, {finishing:.4})");
    assert!(after < 1e-4, "Loop: still sounding after the last pass ({after:.5})");
    let (second, _, _) = energy(false);
    assert!(second < 1e-4, "Once: a second pass sounded ({second:.5})");
}

#[test]
fn every_macro_at_either_end_stays_finite_and_in_range() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for norm in [0.0, 1.0] {
            let mut s = glyph();
            s.parts[0].macros[i] = norm;
            for note in [24u8, 60, 108] {
                let out = play(&s, note, 0.6);
                assert!(out.iter().all(|x| x.is_finite()), "{} at {norm}, note {note}", spec.id);
                assert!(peak(&out) < 1.0, "{} at {norm}, note {note}: peak {}", spec.id, peak(&out));
            }
        }
    }
}

#[test]
fn one_note_at_full_velocity_peaks_between_minus_12_and_0_dbfs() {
    for name in ["A", "Heart", "Checker", "Slope"] {
        let mut s = glyph();
        set(&mut s, "glyph", index(name));
        let p = db(peak(&play(&s, 60, 0.9)));
        assert!((-12.0..=0.0).contains(&p), "{name}: {p:.1} dBFS");
    }
}

#[test]
fn a_released_note_falls_to_silence() {
    let mut s = glyph();
    set(&mut s, "loop", 1.0);
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(0.3) as u32, 60)], 1.2);
    assert!(db(peak(&out[secs(0.75)..])) < -80.0, "{:.1} dB after the release", db(peak(&out[secs(0.75)..])));
}

#[test]
fn a_silent_tail_costs_nothing_extra() {
    let mut synth = Synth::new(SR, BLOCK);
    let t = std::time::Instant::now();
    let out = render(&mut synth, &glyph(), &[on(0, 60, 1.0), off(secs(0.2) as u32, 60)], 5.0);
    assert!(out[secs(1.0)..].iter().all(|x| x.abs() < 1e-6));
    assert!(t.elapsed().as_secs_f32() < 2.5, "5 s took {:?}", t.elapsed());
}
