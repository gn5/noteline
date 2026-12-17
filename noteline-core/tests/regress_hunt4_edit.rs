//! Bug hunt 4: editing and audition timing on unusual grids (ticks 1–9, meters 1–7, tuplets, nudges).

use noteline_core::model::*;
use noteline_core::pad::Button;
use noteline_core::{App, Key, Mods};

fn blank(ticks: u32, beats: u32) -> Song {
    let mut s = Song::demo();
    s.set_meter(beats);
    s.set_ticks(ticks, false);
    for p in &mut s.patterns { for v in p.iter_mut() { v.notes.clear(); v.points.clear(); v.links.clear(); v.hidden = None; } }
    s
}
fn app(ticks: u32, beats: u32) -> App { let mut a = App::new(blank(ticks, beats)); a.cur_v = 0; a.set_row(0); a.seq_cur = 0; a }
fn press(a: &mut App, k: Key) { a.act_down(k, Mods::default(), false, 1.0); a.act_up(k); }
fn hold(a: &mut App, h: Key, k: Key) { a.act_down(h, Mods::default(), false, 1.0); press(a, k); a.act_up(h); }
fn cmd(a: &mut App, k: Key) { a.act_down(k, Mods { cmd: true, ..Mods::default() }, false, 1.0); a.act_up(k); }
fn times(a: &App, vi: usize) -> Vec<f64> { a.voice(vi).notes.keys().map(|k| time_of(*k)).collect() }

/// 3 ticks a beat: row 1 is at 4/3 16ths, its note's key rounds down to 1.3333. Copying that row copies nothing.
#[test]
fn copy_of_a_note_on_a_triplet_tick() {
    let mut a = app(3, 4);
    a.set_row(1);
    press(&mut a, Key::Q);
    assert_eq!(times(&a, 0).len(), 1);
    cmd(&mut a, Key::C);
    let n = a.clip.as_ref().unwrap().voices[0].notes.len();
    assert_eq!(n, 1, "the copy of the cursor's row should hold its note");
}

fn shift(a: &mut App, k: Key) { let m = Mods { shift: true, ..Mods::default() }; a.act_down(k, m, false, 1.0); a.act_up(k); }

/// Cut (copy + delete) of a note on a triplet tick: the note goes, the copy is empty, paste brings nothing back.
#[test]
fn cut_then_paste_on_a_triplet_tick_keeps_the_note() {
    let mut a = app(3, 4);
    a.set_row(1);
    press(&mut a, Key::Q);
    a.pad_down(Button::A, 1.0); a.pad_down(Button::B, 1.0); a.pad_up(Button::B, 1.0); a.pad_up(Button::A, 1.0);
    assert!(a.voice(0).notes.is_empty());
    cmd(&mut a, Key::V);
    assert_eq!(times(&a, 0).len(), 1, "cut + paste in place should give the note back");
}

/// Copy row 0 and paste it on itself (3 ticks a beat): the note on row 1 (key rounded down below the span's end) is
/// taken as part of the span and wiped.
#[test]
fn paste_in_place_leaves_the_next_triplet_tick_alone() {
    let mut a = app(3, 4);
    press(&mut a, Key::Q);                 // row 0
    a.set_row(1); press(&mut a, Key::W);    // row 1, at 4/3
    assert_eq!(times(&a, 0).len(), 2);
    a.set_row(0);
    cmd(&mut a, Key::C);
    assert_eq!(a.clip.as_ref().unwrap().voices[0].notes.len(), 1, "a one-row copy should hold one note");
    cmd(&mut a, Key::V);
    assert_eq!(times(&a, 0).len(), 2, "pasting row 0 onto itself should not delete row 1's note");
}

/// Divide row 0 in two (3 ticks a beat): the note on row 1 is pulled into the divided span.
#[test]
fn divide_leaves_the_next_triplet_note_where_it_is() {
    let mut a = app(3, 4);
    a.set_row(1); press(&mut a, Key::Q);    // the note at 4/3
    a.set_row(0);
    hold(&mut a, Key::D, Key::Digit(2));   // row 0 → two rows
    let t = times(&a, 0);
    assert_eq!(t.len(), 1);
    assert!((t[0] - 4.0 / 3.0).abs() < 1e-3, "the note at 4/3 should stay there, it is at {}", t[0]);
}

/// Select rows 1–2 (3 ticks a beat) and BKSP: the note on row 1 stays.
#[test]
fn deleting_a_selection_from_a_triplet_tick() {
    let mut a = app(3, 4);
    a.set_row(1); press(&mut a, Key::Q);
    shift(&mut a, Key::Down);
    press(&mut a, Key::Backspace);
    assert!(a.voice(0).notes.is_empty(), "the selection's first note should be deleted: {:?}", times(&a, 0));
}

/// A chord group over a triplet tick: a note typed in the leader gives the follower no blank (rounded key vs exact row).
#[test]
fn a_chord_group_on_a_triplet_tick_triggers_together() {
    let mut a = app(3, 4);
    a.cur_v = 1; a.set_row(1);
    press(&mut a, Key::L);                 // column 2 chained to column 1 over row 1
    assert!(!a.voice(1).links.is_empty());
    a.cur_v = 0; a.set_row(1);
    press(&mut a, Key::Q);
    assert_eq!(times(&a, 1).len(), 1, "the follower should get the chord's blank on row 1");
}

/// Duplicate (A then X) over two columns with different splits: the copy is pasted at the first column's row nearest the
/// span's end, not at the end itself. Column 1 is a quintuplet over two beats, column 2 plain 16ths with notes on 0–3:
/// select both over the first beat and duplicate. The copy should be beat 2's 16ths 4–7.
#[test]
fn duplicate_across_columns_with_different_splits_lands_after_the_span() {
    let mut a = app(4, 4);
    let p = a.view_pat_index();
    a.song.patterns[p][0].divide(key(0.0), key(8.0), 5);              // rows 0 1.6 3.2 4.8 6.4
    a.cur_v = 1;
    for r in 0..4 { a.set_row(r); press(&mut a, Key::Q); }
    a.cur_v = 0; a.set_row(0);
    shift(&mut a, Key::Right);                               // anchor column 1 row 0, cursor column 2
    shift(&mut a, Key::Down); shift(&mut a, Key::Down); shift(&mut a, Key::Down);
    assert_eq!(a.sel_span(), (key(0.0), key(4.0)));
    a.pad_down(Button::A, 1.0); a.pad_down(Button::X, 1.0); a.pad_up(Button::X, 1.0); a.pad_up(Button::A, 1.0);
    assert_eq!(times(&a, 1), vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0], "the copy should follow the span, 16th for 16th");
}

/// ENTER in "all sounding" mode on a triplet tick whose key rounds up (8/3 → 2.6667): the cursor's own note is not
/// heard, the one before it is.
#[test]
fn all_sounding_audition_on_a_triplet_tick_plays_the_cursor_note() {
    use noteline_core::app::Audition;
    let mut a = app(3, 4);
    press(&mut a, Key::Q);                                   // row 0: 1
    a.set_row(2); press(&mut a, Key::T);                      // row 2 (8/3): 5
    let here = a.note_at().unwrap().midi;
    let heard: Vec<i32> = a.audition_notes(Audition::Above).iter().filter(|x| x.0 == 0).map(|x| x.1.midi).collect();
    assert_eq!(heard, vec![here], "the note under the cursor should be the one heard");
}

/// N+→ held stops at half a tick: with 3 ticks a beat that is 2/3 of a 16th, but the step rounds to 1/100 after the
/// clamp, giving 0.67, past half a tick: ENTER (tick mode) on the note's own tick in another column no longer hears it.
#[test]
fn nudge_stops_at_half_a_tick_with_3_ticks() {
    use noteline_core::app::Audition;
    let mut a = app(3, 4);
    press(&mut a, Key::Q);
    a.cur_v = 1; press(&mut a, Key::Q);
    a.cur_v = 0;
    a.act_down(Key::N, Mods::default(), false, 1.0);         // nudge
    for _ in 0..30 { a.act_down(Key::Right, Mods::default(), false, 1.0); a.act_up(Key::Right); }
    a.act_up(Key::N);
    let off = a.note_at().unwrap().off;
    a.cur_v = 1;
    let heard: Vec<usize> = a.audition_notes(Audition::Tick).iter().map(|x| x.0).collect();
    assert_eq!(heard, vec![0, 1], "ENTER on the tick should hear the note nudged off it");
    assert!(off <= a.song.grid() / 2, "nudge {off} is past half a tick ({})", a.song.grid() / 2);
}


/// Lead-in (SHIFT+D+n) over two selected columns with different splits: each column resplits its own rows that start
/// in the span (`resplit`), not the span itself (plain D+n uses `divide`, which cuts rows at the span's ends), so the
/// two columns get lead-ins over different times. Column 2 has a triplet over beat 1; select 16th 2 of column 1 to the
/// cursor on beat 2 of column 2 and lead in 3: both should get rows 2, 2.67, 3.33.
#[test]
fn lead_in_gives_every_selected_column_the_same_rows() {
    let mut a = app(4, 4);
    let p = a.view_pat_index();
    a.song.patterns[p][1].divide(key(0.0), key(4.0), 3);               // rows 0 1.33 2.67 4 5 …
    a.cur_v = 0; a.set_row(2);                                // t = 2
    shift(&mut a, Key::Right);                               // column 2, row 1.33
    a.set_row(3);                                             // column 2, row 4
    assert_eq!((a.cur_v, a.row_time()), (1, key(4.0)));
    assert_eq!(a.lead_in_span(), Some((key(2.0), key(4.0))));
    a.act_down(Key::D, Mods { shift: true, ..Mods::default() }, false, 1.0);
    a.act_down(Key::Digit(3), Mods { shift: true, ..Mods::default() }, false, 1.0);
    a.act_up(Key::Digit(3)); a.act_up(Key::D);
    let rows = |a: &App, vi: usize| -> Vec<f64> { a.voice(vi).rows.iter().copied().filter(|t| *t >= key(2.0) && *t < key(4.0)).map(|t| (time_of(t) * 1000.0).round() / 1000.0).collect() };
    assert_eq!(rows(&a, 0), vec![2.0, 2.667, 3.333]);
    assert_eq!(rows(&a, 1), rows(&a, 0), "both columns should get the same lead-in");
}
